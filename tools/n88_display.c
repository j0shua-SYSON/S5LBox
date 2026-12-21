/*
 * S5LBox - original N88 iBoot DSIM initialization for host kernel entry.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "n88_display.h"

#include <stdlib.h>
#include <string.h>

#define IMAGE UINT32_C(0x4ff00000)
#define PANEL_TABLE (IMAGE + 0x2b244u)
#define READY (IMAGE + 0x2d3d0u)
#define REPLY (IMAGE + 0x2cf00u)
#define RESET_PIN (S5L8920_GPIO_BASE + 4 * S5L8920_PINOT_RESET_PIN)
#define GATE (S5L8920_CLOCK_GATE_BASE + 4 * S5L8920_DSIM_GATE)
#define STACK UINT32_C(0x42018000)
#define RESUME UINT32_C(0x42000100)

typedef struct {
    s5l8920_t *board;
    const uint8_t *image;
    uint32_t stack[96 + 7], lanes[2];
    bool saved[96 + 7], programmed[2];
    uint64_t ticks;
    unsigned writes, delays;
    bool refused, ready;
    const n88_panel_setup_t *panel;
    uint8_t reply[0x24];
    uint32_t raw_mask, id_mask;
    unsigned steps, panel_steps, packets, replies;
    bool panel_call, producer;
} display_call_t;

static bool within(uint32_t address, uint32_t start, unsigned size, unsigned n) {
    return address >= start && (uint64_t)address + n <= (uint64_t)start + size;
}

static bool code(uint32_t address, unsigned n) {
    /* Controller body, gate helper, delay, counter, conversion and divide. */
    static const struct { uint32_t start, size; } ranges[] = {
        {0x95b4, 0x234}, {0x13f1c, 0x2a}, {0x14ec0, 0x46},
        {0x4bd4, 0x26}, {0x4c08, 4}, {0x23048, 14}, {0x21d28, 0xf4}
    };
    for (size_t i = 0; i < sizeof ranges / sizeof ranges[0]; ++i)
        if (within(address, IMAGE + ranges[i].start, ranges[i].size, n)) return true;
    return false;
}

static bool panel_code(uint32_t address, unsigned n) {
    /* GPIO, NOP and high speed request, panel query and decoder, LCD
     * producer, property lookup, name comparison and byte copy. */
    static const struct { uint32_t start, size; } ranges[] = {
        {0x2030, 0x3c}, {0x6460, 0x18}, {0x6498, 0x8a}, {0x98f4, 0x34},
        {0x9940, 0x104}, {0x662c, 0xf4}, {0xcb48, 0x58}, {0x23158, 0x28},
        {0x22bb4, 0x31c}
    };
    for (size_t i = 0; i < sizeof ranges / sizeof ranges[0]; ++i)
        if (within(address, IMAGE + ranges[i].start, ranges[i].size, n)) return true;
    return false;
}

static bool failed(void *context) {
    display_call_t *c = context;
    return c->refused || arm_bus_access_failed(&c->board->bus);
}

static uint32_t little_endian(const uint8_t *p, unsigned n) {
    uint32_t value = 0;
    for (unsigned i = 0; i < n; ++i) value |= (uint32_t)p[i] << (8 * i);
    return value;
}

static uint32_t read_value(void *context, uint32_t address, unsigned n) {
    display_call_t *c = context;
    if (failed(c)) return 0;
    if (c->panel_call) {
        if (panel_code(address, n) || within(address, IMAGE + 0x65d4, 4, n) ||
            within(address, IMAGE + 0x6720, 0x20, n) ||
            within(address, IMAGE + 0x24798, 0x20, n) ||
            within(address, IMAGE + 0xcba0, 4, n))
            return little_endian(c->image + (address - IMAGE), n);
        if (within(address, REPLY, sizeof c->reply, n))
            return little_endian(c->reply + (address - REPLY), n);
        if (address == RESET_PIN && n == 4)
            return c->board->bus.read32(c->board->bus.ctx, address);
        if (c->producer && address == IMAGE + 0x30280 && n == 4) return c->panel->tree;
        if (c->producer && within(address, c->panel->tree, c->panel->length, n))
            return little_endian(c->board->ram + (address - S5L8920_RAM_BASE), n);
    }
    if (code(address, n) || within(address, PANEL_TABLE, 64, n) ||
        within(address, IMAGE + 0x97ec, 8, n)) {
        return little_endian(c->image + (address - IMAGE), n);
    }
    if (n == 4 && !(address & 3)) {
        if (within(address, STACK - 384, sizeof c->stack, n)) {
            unsigned index = (address - (STACK - 384)) / 4;
            if (c->saved[index]) return c->stack[index];
        } else if (within(address, READY + 4, sizeof c->lanes, n)) {
            unsigned index = (address - READY - 4) / 4;
            if (c->programmed[index]) return c->lanes[index];
        } else if (address == S5L8920_PMGR_BASE + S5L8920_TIMEBASE_LOW) {
            return (uint32_t)c->ticks;
        } else if (address == S5L8920_PMGR_BASE + S5L8920_TIMEBASE_HIGH) {
            return (uint32_t)(c->ticks >> 32);
        } else if (address == GATE || within(address, S5L8920_DSIM_BASE, 0x80, n)) {
            return c->board->bus.read32(c->board->bus.ctx, address);
        }
    }
    c->refused = true;
    return 0;
}

static void write_value(void *context, uint32_t address, unsigned n, uint32_t value) {
    display_call_t *c = context;
    if (failed(c)) return;
    if (c->panel_call) {
        if (!c->producer && address == RESET_PIN && n == 4) {
            c->board->bus.write32(c->board->bus.ctx, address, value);
            return;
        }
        if (!c->producer && within(address, REPLY, sizeof c->reply, n)) {
            for (unsigned i = 0; i < n; ++i)
                c->reply[address - REPLY + i] = (uint8_t)(value >> (8 * i));
            return;
        }
        if (c->producer && within(address, c->panel->tree, c->panel->length, n)) {
            const n88_panel_setup_t *p = c->panel;
            uint32_t mask = (1u << n) - 1u;
            if (within(address, p->id, 4, n)) c->id_mask |= mask << (address - p->id);
            else if (within(address, p->raw, PINOT_PANEL_ID_BYTES, n))
                c->raw_mask |= mask << (address - p->raw);
            else {
                c->refused = true;
                return;
            }
            uint8_t *out = c->board->ram + (address - S5L8920_RAM_BASE);
            for (unsigned i = 0; i < n; ++i) out[i] = (uint8_t)(value >> (8 * i));
            return;
        }
    }
    if (n == 1 && address == READY) {
        c->ready = value == 1;
        return;
    }
    if (n == 4 && !(address & 3)) {
        if (within(address, STACK - 384, 384, n)) {
            unsigned index = (address - (STACK - 384)) / 4;
            c->stack[index] = value;
            c->saved[index] = true;
            return;
        }
        if (within(address, READY + 4, sizeof c->lanes, n)) {
            unsigned index = (address - READY - 4) / 4;
            c->lanes[index] = value;
            c->programmed[index] = true;
            return;
        }
        if (address == GATE || within(address, S5L8920_DSIM_BASE, 0x80, n)) {
            c->board->bus.write32(c->board->bus.ctx, address, value);
            if (!c->panel_call && address != GATE && !failed(c)) ++c->writes;
            return;
        }
    }
    c->refused = true;
}

#define DISPLAY_ACCESS(bits) \
static uint##bits##_t read##bits(void *ctx, uint32_t address) { \
    return (uint##bits##_t)read_value(ctx, address, (bits)/8u); \
} \
static void write##bits(void *ctx, uint32_t address, uint##bits##_t value) { \
    write_value(ctx, address, (bits)/8u, value); \
}
DISPLAY_ACCESS(8)
DISPLAY_ACCESS(16)
DISPLAY_ACCESS(32)

bool n88_display_tick(s5l8920_t *m, unsigned ns) {
    if (!s5l8920_dsim_board_system_clock(m, 1) ||
        !s5l8920_dsim_board_phy_clock(m, 1)) return false;
    if (!m->pinot) return true;
    return s5l8920_dsim_board_escape_clock(m, 1) &&
           pinot_panel_advance(m->pinot, ns) && s5l8920_pinot_service(m);
}

static bool advance(display_call_t *c) {
    ++c->ticks;
    const s5l8920_dsim_packet_t *link = &c->board->dsim->packet;
    unsigned tx = link->tx_count, rx = link->rx_count;
    if (!n88_display_tick(c->board, c->ticks % 3 == 1 ? 41 : 42)) return false;
    if (link->tx_count < tx) ++c->packets;
    if (link->rx_count > rx) ++c->replies;
    return true;
}

static bool initialize(display_call_t *c, arm_cpu_t *cpu, const arm_bus_t *bus,
                       const arm_a8_config_t *config) {
    if (!arm_reset_cortex_a8(cpu, bus, config)) return false;
    /* Prepared state immediately after the logging call. The push pair
     * in the prologue saved r8, r10, r4-r7 and lr in increasing order. */
    static const unsigned saved[] = {8, 10, 4, 5, 6, 7, 14};
    for (unsigned i = 0; i < 7; ++i) {
        c->stack[96 + i] = saved[i] == 14 ? RESUME | 1u : 0x12340000u + saved[i];
        c->saved[96 + i] = true;
    }
    cpu->cpsr = ARM_MODE_SVC | ARM_CPSR_I | ARM_CPSR_F | ARM_CPSR_T;
    cpu->r[4] = PANEL_TABLE;
    cpu->r[7] = STACK + 20;
    cpu->r[13] = STACK;
    cpu->r[14] = IMAGE + 0x95b5;
    cpu->r[15] = IMAGE + 0x95b4;
    while (cpu->r[15] != RESUME) {
        if (c->steps >= 500000 || !code(cpu->r[15], 2)) return false;
        if (cpu->r[15] == IMAGE + 0x14ec0) ++c->delays;
        if (arm_step(cpu) != ARM_OK || failed(c)) return false;
        /* Independent setup epoch. Supply one tick in each domain per
         * instruction and leave the kernel timebase at its own origin. */
        ++c->steps;
        if (!advance(c)) return false;
    }
    for (unsigned i = 0; i < 6; ++i)
        if (cpu->r[saved[i]] != c->stack[96 + i]) return false;
    return !cpu->r[0] && cpu->r[13] == STACK + 28 && c->ready && c->delays == 2;
}

bool n88_display_readback(s5l8920_dsim_t *controller, const n88_dsim_inputs_t *inputs) {
    if (!controller || !inputs) return false;
    const uint8_t *p = inputs->bytes;
    uint32_t timer = little_endian(p + 4, 4);
    if (timer > S5L8920_DSIM_TIMER_REMAINING) return false;
    s5l8920_dsim_readback_input_t r = {
        .known = little_endian(p, 4),
        .timer = (s5l8920_dsim_timer_readback_t)timer
    };
    for (unsigned i = 0; i < 32; ++i) r.word[i] = little_endian(p + 8 + i * 4, 4);
    return s5l8920_dsim_configure_readback(controller, &r);
}

/* Independent calls with explicit caller state. No result or polling
 * condition is supplied by the host. The original timeout and error
 * branches leave the supported execution ranges and fail preparation. */
static bool panel_run(display_call_t *c, arm_cpu_t *cpu, uint32_t entry, uint32_t end,
                      uint32_t r0, uint32_t r1, uint32_t r4) {
    memset(c->saved, 0, sizeof c->saved);
    cpu->cpsr = ARM_MODE_SVC | ARM_CPSR_I | ARM_CPSR_F | ARM_CPSR_T;
    cpu->r[0] = r0;
    cpu->r[1] = r1;
    cpu->r[2] = 0;
    cpu->r[4] = r4;
    cpu->r[13] = STACK - 16;
    cpu->r[14] = RESUME | 1u;
    cpu->r[15] = IMAGE + entry;
    c->panel_call = true;
    while (cpu->r[15] != end) {
        uint32_t pc = cpu->r[15];
        if (c->panel_steps >= 6500000 || (!panel_code(pc, 2) && !code(pc, 2)) ||
            arm_step(cpu) != ARM_OK || failed(c) || !advance(c)) return false;
        ++c->panel_steps;
    }
    c->panel_call = false;
    return cpu->r[13] == STACK - 16;
}

/* These are caller-supplied quiescent intervals, in microseconds, from
 * the original reset and HS sequence. No queued transaction may be
 * skipped by the batched clocks. */
static bool panel_wait(display_call_t *c, unsigned us) {
    s5l8920_t *m = c->board;
    const s5l8920_dsim_packet_t *p = &m->dsim->packet;
    if (p->tx_count || p->rx_count || p->bus != S5L8920_DSIM_BUS_IDLE ||
        m->pinot->reply_pending) return false;
    uint64_t cycles = (uint64_t)us * 24;
    c->ticks += cycles;
    return s5l8920_dsim_board_system_clock(m, cycles) &&
           s5l8920_dsim_board_phy_clock(m, cycles) &&
           s5l8920_dsim_board_escape_clock(m, cycles) &&
           pinot_panel_advance(m->pinot, (uint64_t)us * 1000);
}

static bool start_panel(display_call_t *c, arm_cpu_t *cpu, const arm_bus_t *bus,
                        const arm_a8_config_t *config, pinot_panel_t *panel) {
    const n88_panel_setup_t *s = c->panel;
    if (!s->identity || !within(s->tree, S5L8920_RAM_BASE, S5L8920_RAM_SIZE, s->length) ||
        !within(s->node, s->tree, s->length, 8) || !within(s->id, s->tree, s->length, 4) ||
        !within(s->raw, s->tree, s->length, 16)) return false;
    const s5l8920_dsim_packet_input_t link = {3, 4, 32, 4, 16};
    pinot_panel_input_t input = {
        .channel = 0, .reset_low_ns = 1000000, .reset_release_ns = 5000000,
        .sleep_out_ns = 100000000, .sleep_in_ns = 100000000, .reply_ns = 5000
    };
    memcpy(input.identity, s->identity, sizeof input.identity);
    return s5l8920_dsim_configure_packet(c->board->dsim, &link) &&
           pinot_panel_configure(panel, &input) &&
           s5l8920_pinot_attach(c->board, panel) && pinot_panel_power(panel, true) &&
           arm_reset_cortex_a8(cpu, bus, config) &&
           panel_run(c, cpu, 0x2030, RESUME, 0x500, 0, 0) && !panel->reset_high &&
           panel_wait(c, 10000);
}

static bool query_panel(display_call_t *c, arm_cpu_t *cpu, const arm_bus_t *bus,
                        const arm_a8_config_t *config) {
    const n88_panel_setup_t *p = c->panel;
    if (!arm_reset_cortex_a8(cpu, bus, config) ||
        !panel_run(c, cpu, 0x2030, RESUME, 0x500, 1, 0) ||
        !c->board->pinot->reset_valid || !panel_wait(c, 7000) ||
        !panel_run(c, cpu, 0x6460, IMAGE + 0x6478, 0, 0, 0) ||
        !panel_wait(c, 25000)) return false;
    /* The prepared query has no saved ID or configuration override.
     * Its scratch buffer starts in zero-initialized iBoot BSS. */
    if (!panel_run(c, cpu, 0x6498, IMAGE + 0x6522, 0, 0, REPLY + 0x10) ||
        c->packets != 2 || c->replies != 1 ||
        memcmp(c->reply, p->identity, PINOT_PANEL_ID_BYTES)) return false;
    c->producer = true;
    if (!panel_run(c, cpu, 0x662c, RESUME, p->node, 0, 0)) return false;
    uint8_t *ram = c->board->ram;
    return !cpu->r[0] && c->id_mask == 0xf && c->raw_mask == 0x7fff &&
           !memcmp(ram + (p->id - S5L8920_RAM_BASE), c->reply + 0x14, 4) &&
           !memcmp(ram + (p->raw - S5L8920_RAM_BASE), c->reply, PINOT_PANEL_ID_BYTES);
}

bool n88_display_init(n88_display_t *display, s5l8920_t *board,
                      const uint8_t *iboot, const arm_a8_config_t *config,
                      const n88_dsim_inputs_t *inputs, const n88_panel_setup_t *panel) {
    if (!display || !board || !board->ram || board->dsim || board->timebase_ticks ||
        !board->clock_gate[S5L8920_DSIM_GATE].configured || !iboot || !config) return false;
    /* Explicit idle/reset and settling assumptions for this experiment.
     * No initial values for unknown passive words are supplied here. */
    const s5l8920_dsim_input_t input = {
        {24000000, 0x0010010f, 0xffff, 0, UINT32_MAX}, 3, 2, 5, 7, 24000
    };
    if (!s5l8920_dsim_configure(&display->controller, &input) ||
        (inputs && !n88_display_readback(&display->controller, inputs)) ||
        !s5l8920_dsim_attach(board, &display->controller)) return false;
    display_call_t call = {.board = board, .image = iboot, .panel = panel};
    arm_bus_t bus = {
        .ctx = &call, .read8 = read8, .read16 = read16, .read32 = read32,
        .write8 = write8, .write16 = write16, .write32 = write32,
        .access_failed = failed
    };
    arm_cpu_t *cpu = calloc(1, sizeof *cpu);
    if (!cpu) return false;
    bool complete = (!panel || start_panel(&call, cpu, &bus, config, &display->panel)) &&
                    initialize(&call, cpu, &bus, config) &&
                    (!panel || query_panel(&call, cpu, &bus, config));
    free(cpu);
    if (!complete) return false;
    display->steps = call.steps;
    display->panel_steps = call.panel_steps;
    display->packets = call.packets;
    display->replies = call.replies;
    display->delays = call.delays;
    display->writes = call.writes;
    return true;
}
