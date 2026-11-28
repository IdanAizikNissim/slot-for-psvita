// Networking for slot's HTTP clients (art downloads; std::net, ureq, rustls).
//
// newlib's BSD sockets and getaddrinfo sit on SceNet, which an app must load
// and initialise itself; until it does, every socket call fails. The Vita
// OS owns the Wi-Fi connection, so slot only reads its state (SceNetCtl).
#include <psp2/net/net.h>
#include <psp2/net/netctl.h>
#include <psp2/sysmodule.h>

#include <atomic>
#include <cstdio>
#include <cstdlib>
#include <cstring>

#include "slot_vita_shim.h"
#include "shim_internal.h"

// SceNet's own heap for sockets and buffers. RetroArch and most homebrew
// use 1 MiB; the file server keeps several browser connections open at once
// while art downloads run.
static const int NET_MEMORY = 4 * 1024 * 1024;

static std::atomic<bool> net_up{false};

extern "C" void svs_net_start(void) {
	char msg[128];
	int r = sceSysmoduleLoadModule(SCE_SYSMODULE_NET);
	if (r < 0) {
		snprintf(msg, sizeof msg, "net: SceNet module did not load (0x%08x)", (unsigned)r);
		svs_log(msg);
		return;
	}
	SceNetInitParam param;
	param.memory = std::malloc(NET_MEMORY);
	param.size = NET_MEMORY;
	param.flags = 0;
	r = sceNetInit(&param);
	if (r < 0) {
		snprintf(msg, sizeof msg, "net: sceNetInit failed (0x%08x)", (unsigned)r);
		svs_log(msg);
		std::free(param.memory);
		return;
	}
	r = sceNetCtlInit();
	if (r < 0) {
		snprintf(msg, sizeof msg, "net: sceNetCtlInit failed (0x%08x)", (unsigned)r);
		svs_log(msg);
		return;
	}
	net_up = true;
	svs_log("net: up");
}

extern "C" int svs_net_status(char *ssid, uint32_t ssid_len, char *ip, uint32_t ip_len) {
	if (ssid_len)
		ssid[0] = '\0';
	if (ip_len)
		ip[0] = '\0';
	if (!net_up)
		return SVS_NET_OFF;
	int state = SCE_NETCTL_STATE_DISCONNECTED;
	if (sceNetCtlInetGetState(&state) < 0)
		return SVS_NET_OFF;
	switch (state) {
	case SCE_NETCTL_STATE_CONNECTED: {
		SceNetCtlInfo info;
		if (ssid_len && sceNetCtlInetGetInfo(SCE_NETCTL_INFO_GET_SSID, &info) >= 0)
			snprintf(ssid, ssid_len, "%s", info.ssid);
		if (ip_len && sceNetCtlInetGetInfo(SCE_NETCTL_INFO_GET_IP_ADDRESS, &info) >= 0)
			snprintf(ip, ip_len, "%s", info.ip_address);
		return SVS_NET_CONNECTED;
	}
	case SCE_NETCTL_STATE_CONNECTING:
	case SCE_NETCTL_STATE_FINALIZING:
		return SVS_NET_CONNECTING;
	default:
		return SVS_NET_IDLE;
	}
}
