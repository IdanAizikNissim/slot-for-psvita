/* Static libretro core registry (see dl_static.c). */
#ifndef SLOT_VITA_CORES_H
#define SLOT_VITA_CORES_H

typedef struct {
	const char *name; /* unprefixed libretro symbol, e.g. "retro_run" */
	void *addr;
} SvsStaticSym;

typedef struct {
	const char *name; /* core name as slot calls it, e.g. "mgba" */
	const SvsStaticSym *syms; /* terminated by {NULL, NULL} */
} SvsStaticCore;

/* Terminated by {NULL, NULL}. Defined in cores_none.c until real cores are
 * linked, then in the generated cores.c. */
extern const SvsStaticCore svs_static_cores[];

#endif
