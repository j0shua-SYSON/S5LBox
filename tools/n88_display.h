/*
 * S5LBox - optional N88 display controller setup for host kernel entry.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#ifndef S5LBOX_N88_DISPLAY_H
#define S5LBOX_N88_DISPLAY_H

#include "s5l8920.h"

#define N88_IBOOT_SIZE 180224u

typedef struct {
    s5l8920_dsim_t controller;
    unsigned steps, delays, writes;
    pinot_panel_t panel;
    unsigned panel_steps, packets, replies;
} n88_display_t;

/* Little-endian presence mask, timer view and 32 register words.
 * Only passive observations are accepted by the controller. */
typedef struct {
    uint8_t bytes[34 * 4];
} n88_dsim_inputs_t;

bool n88_display_readback(s5l8920_dsim_t *controller, const n88_dsim_inputs_t *inputs);

/* Targets are the two placeholder values in the already validated LCD
 * node of the guest's tree. Only the first 15 raw bytes are produced. */
typedef struct {
    const uint8_t *identity;
    uint32_t tree, length, node, id, raw;
} n88_panel_setup_t;

bool n88_display_tick(s5l8920_t *board, unsigned ns);

/* Borrow a verified N88_IBOOT_SIZE image for this call only. On failure
 * discard the fresh board and display together. Both must remain at fixed
 * addresses for the lifetime of the board. */
bool n88_display_init(n88_display_t *display, s5l8920_t *board,
                      const uint8_t *iboot, const arm_a8_config_t *config,
                      const n88_dsim_inputs_t *inputs, const n88_panel_setup_t *panel);

#endif
