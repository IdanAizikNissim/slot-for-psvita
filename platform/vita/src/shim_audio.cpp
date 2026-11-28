// SceAudioOut port for the Rust audio thread (crates/slot-vita/src/audio.rs).
#include <psp2/audioout.h>

#include "slot_vita_shim.h"

extern "C" int svs_audio_open(uint32_t rate, uint32_t grain_frames) {
	int port = sceAudioOutOpenPort(SCE_AUDIO_OUT_PORT_TYPE_BGM, (int)grain_frames, (int)rate,
	                               SCE_AUDIO_OUT_MODE_STEREO);
	if (port >= 0) {
		int vol[2] = {SCE_AUDIO_VOLUME_0DB, SCE_AUDIO_VOLUME_0DB};
		sceAudioOutSetVolume(port, (SceAudioOutChannelFlag)(SCE_AUDIO_VOLUME_FLAG_L_CH | SCE_AUDIO_VOLUME_FLAG_R_CH), vol);
	}
	return port;
}

extern "C" int svs_audio_output(int port, const int16_t *samples) {
	return sceAudioOutOutput(port, samples);
}

extern "C" void svs_audio_close(int port) {
	if (port >= 0)
		sceAudioOutReleasePort(port);
}
