// SceCtrl + SceTouch sampling for slot_input::InputSource
// (crates/slot-vita/src/input.rs does the mapping and edge detection).
#include <psp2/ctrl.h>
#include <psp2/touch.h>

#include <cstring>

#include "slot_vita_shim.h"
#include "shim_internal.h"

extern "C" void svs_input_start(void) {
	sceCtrlSetSamplingMode(SCE_CTRL_MODE_ANALOG_WIDE);
	sceTouchSetSamplingState(SCE_TOUCH_PORT_FRONT, SCE_TOUCH_SAMPLING_STATE_START);
	sceTouchSetSamplingState(SCE_TOUCH_PORT_BACK, SCE_TOUCH_SAMPLING_STATE_START);
}

extern "C" void svs_input_read(SvsPad *out) {
	std::memset(out, 0, sizeof *out);
	SceCtrlData pad;
	std::memset(&pad, 0, sizeof pad);
	if (sceCtrlPeekBufferPositive(0, &pad, 1) > 0) {
		out->buttons = pad.buttons;
		out->lx = pad.lx;
		out->ly = pad.ly;
		out->rx = pad.rx;
		out->ry = pad.ry;
	} else {
		out->lx = out->ly = out->rx = out->ry = 128;
	}

	SceTouchData touch;
	if (sceTouchPeek(SCE_TOUCH_PORT_FRONT, &touch, 1) > 0) {
		out->front_touches = (uint8_t)touch.reportNum;
		if (touch.reportNum > 0) {
			out->front_x = touch.report[0].x;
			out->front_y = touch.report[0].y;
		}
	}
	if (sceTouchPeek(SCE_TOUCH_PORT_BACK, &touch, 1) > 0) {
		out->rear_touches = (uint8_t)touch.reportNum;
		for (int i = 0; i < touch.reportNum && i < SCE_TOUCH_MAX_REPORT; i++) {
			if (touch.report[i].x < SVS_REAR_SPLIT_X)
				out->rear_left++;
			else
				out->rear_right++;
		}
	}
}
