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
} n88_display_t;

/* Borrow a verified N88_IBOOT_SIZE image for this call only. On failure
 * discard the fresh board and display together. Both must remain at fixed
 * addresses for the lifetime of the board. */
bool n88_display_init(n88_display_t *display, s5l8920_t *board,
                      const uint8_t *iboot, const arm_a8_config_t *config);

#endif
