// Shim-internal setup hooks, called from main.cpp only.
#pragma once

extern "C" {
void svs_log_open(const char *root);
void svs_power_start(void);
void svs_input_start(void);
void svs_net_start(void);
}
