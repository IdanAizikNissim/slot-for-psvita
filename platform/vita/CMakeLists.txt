# slot for PS Vita.
#
#   cmake -S platform/vita -B build/vita -G Ninja && cmake --build build/vita
#
# Builds the Rust frontend (crates/slot-vita) as a staticlib with a pinned
# nightly, links it with the C++ platform shim, vitaGL and the statically
# linked libretro cores, and packages slot.vpk.
cmake_minimum_required(VERSION 3.20)

if(NOT DEFINED CMAKE_TOOLCHAIN_FILE)
  if(DEFINED ENV{VITASDK})
    set(CMAKE_TOOLCHAIN_FILE "$ENV{VITASDK}/share/vita.toolchain.cmake" CACHE PATH "toolchain file")
  else()
    message(FATAL_ERROR "Please define VITASDK to point to your SDK path!")
  endif()
endif()

project(slot C CXX)
include("$ENV{VITASDK}/share/vita.cmake" REQUIRED)

set(VITA_APP_NAME "slot.")
set(VITA_TITLEID  "SLOT00001")
set(VITA_VERSION  "01.00")

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_C_FLAGS "${CMAKE_C_FLAGS} -Wall -O2")
set(CMAKE_CXX_FLAGS "${CMAKE_CXX_FLAGS} -Wall -O2 -fno-exceptions")

# Extended memory budget (~365 MiB) for the frontend, cores and vitaGL.
set(VITA_MKSFOEX_FLAGS "${VITA_MKSFOEX_FLAGS} -d ATTRIBUTE2=12")

# ---- Rust frontend ----------------------------------------------------------

set(SLOT_REPO "${CMAKE_CURRENT_SOURCE_DIR}/../..")
file(READ "${CMAKE_CURRENT_SOURCE_DIR}/rust-nightly.txt" SLOT_RUST_NIGHTLY)
string(STRIP "${SLOT_RUST_NIGHTLY}" SLOT_RUST_NIGHTLY)
set(SLOT_RUST_TARGET armv7-sony-vita-newlibeabihf)
set(SLOT_RUST_PROFILE vita CACHE STRING "cargo profile for the frontend (vita or dev)")
if(SLOT_RUST_PROFILE STREQUAL "dev")
  set(SLOT_RUST_OUTDIR debug)
else()
  set(SLOT_RUST_OUTDIR ${SLOT_RUST_PROFILE})
endif()
set(SLOT_RUST_TARGET_DIR "${CMAKE_CURRENT_BINARY_DIR}/cargo")
set(SLOT_RUST_LIB "${SLOT_RUST_TARGET_DIR}/${SLOT_RUST_TARGET}/${SLOT_RUST_OUTDIR}/libslot_vita.a")

add_custom_target(slot_rust
  COMMAND ${CMAKE_COMMAND} -E env
    "PATH=$ENV{VITASDK}/bin:$ENV{PATH}"
    "CC_armv7_sony_vita_newlibeabihf=arm-vita-eabi-gcc"
    "CXX_armv7_sony_vita_newlibeabihf=arm-vita-eabi-g++"
    "AR_armv7_sony_vita_newlibeabihf=arm-vita-eabi-ar"
    "CARGO_TARGET_DIR=${SLOT_RUST_TARGET_DIR}"
    cargo +${SLOT_RUST_NIGHTLY} build
      -Z build-std=std,panic_abort
      --target ${SLOT_RUST_TARGET}
      --profile ${SLOT_RUST_PROFILE}
      -p slot-vita
  WORKING_DIRECTORY "${SLOT_REPO}"
  BYPRODUCTS "${SLOT_RUST_LIB}"
  USES_TERMINAL
  COMMENT "cargo: slot-vita (${SLOT_RUST_PROFILE}, ${SLOT_RUST_NIGHTLY})"
)

add_library(slot_rust_lib STATIC IMPORTED)
set_target_properties(slot_rust_lib PROPERTIES IMPORTED_LOCATION "${SLOT_RUST_LIB}")
add_dependencies(slot_rust_lib slot_rust)

# ---- Cores --------------------------------------------------------------------

# cores/build-cores.sh produces build/vita-cores/{cores.c,libcore_*.a}. Without
# it every game runs slot's MockCore.
set(SLOT_CORES_DIR "${CMAKE_CURRENT_BINARY_DIR}/../vita-cores" CACHE PATH "prebuilt static cores")
if(EXISTS "${SLOT_CORES_DIR}/cores.c")
  file(GLOB SLOT_CORE_LIBS "${SLOT_CORES_DIR}/libcore_*.a")
  set(SLOT_CORES_SRC "${SLOT_CORES_DIR}/cores.c")
  message(STATUS "slot: linking cores ${SLOT_CORE_LIBS}")
else()
  set(SLOT_CORE_LIBS "")
  set(SLOT_CORES_SRC src/cores_none.c)
  message(STATUS "slot: no static cores found in ${SLOT_CORES_DIR}; games will run MockCore")
endif()

# ---- eboot --------------------------------------------------------------------

add_executable(slot
  src/main.cpp
  src/shim_gl.cpp
  src/shim_input.cpp
  src/shim_audio.cpp
  src/shim_sys.cpp
  src/shim_net.cpp
  src/dl_static.c
  src/vm_block.c
  src/gpsp_vm.c
  ${SLOT_CORES_SRC}
)
target_include_directories(slot PRIVATE include src)

# vitagl/build-vitagl.sh builds vitaGL with its GLSL shader cache, which the
# SDK package leaves out (without it every boot recompiles slot's shaders).
set(SLOT_VITAGL_DIR "${CMAKE_CURRENT_BINARY_DIR}/../vita-vitagl" CACHE PATH "vitaGL built with HAVE_SHADER_CACHE")
if(EXISTS "${SLOT_VITAGL_DIR}/libvitaGL.a")
  set(SLOT_VITAGL "${SLOT_VITAGL_DIR}/libvitaGL.a")
  target_include_directories(slot BEFORE PRIVATE "${SLOT_VITAGL_DIR}/include")
  message(STATUS "slot: vitaGL with shader cache from ${SLOT_VITAGL_DIR}")
else()
  set(SLOT_VITAGL vitaGL)
  message(WARNING "slot: using the SDK's vitaGL, which has no shader cache; run platform/vita/vitagl/build-vitagl.sh")
endif()
# Rust's std carries unix APIs the Vita lacks (lchown, mkfifo, ...); drop
# everything unreachable instead of resolving it.
# --wrap=write: main.cpp routes fd 2 (eprintln!) to Logs/slot.log.
# --wrap=statvfs: shim_sys.cpp answers it from sceAppMgrGetDevInfo.
# __sce_headroom: vita-elf-create appends about 4 KiB of SCE data to the code
# segment, and the data segment starts at the next 64 KiB boundary, so
# without headroom roughly one build in sixteen failed with "segment 1
# overlaps" depending on the code's size. The SDK's linker script adds it.
target_link_options(slot PRIVATE -Wl,--gc-sections -Wl,--wrap=write -Wl,--wrap=statvfs
  -Wl,--defsym,__sce_headroom=0x2000)

target_link_libraries(slot
  slot_rust_lib
  ${SLOT_CORE_LIBS}
  ${SLOT_VITAGL}
  vitashark
  SceShaccCgExt
  mathneon
  taihen_stub
  SceShaccCg_stub
  SceKernelDmacMgr_stub
  SceIme_stub
  SceDisplay_stub
  SceGxm_stub
  SceCommonDialog_stub
  SceSysmodule_stub
  SceCtrl_stub
  SceTouch_stub
  SceAudio_stub
  ScePower_stub
  SceRtc_stub
  SceAppMgr_stub
  SceAppUtil_stub
  SceNet_stub
  SceNetCtl_stub
  SceLibKernel_stub
  SceKernelThreadMgr_stub
  SceIofilemgr_stub
  stdc++
  pthread
  m
  c
)

vita_create_self(eboot.bin slot)

set(SCE_SYS "${CMAKE_CURRENT_SOURCE_DIR}/sce_sys")
set(VPK_FILES)
foreach(f icon0.png livearea/contents/bg.png livearea/contents/startup.png livearea/contents/template.xml)
  if(EXISTS "${SCE_SYS}/${f}")
    list(APPEND VPK_FILES FILE "${SCE_SYS}/${f}" "sce_sys/${f}")
  endif()
endforeach()

vita_create_vpk(slot.vpk ${VITA_TITLEID} eboot.bin
  VERSION ${VITA_VERSION}
  NAME ${VITA_APP_NAME}
  ${VPK_FILES}
)
