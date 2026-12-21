/*
 * S5LBox - isolated N88 iBoot NAND discovery for kernel entry.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "n88_handoff.h"
#include "n88_nand.h"
#include "devicetree.h"

#include <stdlib.h>
#include <string.h>

#define IMAGE      UINT32_C(0x4ff00000)
#define BSS        UINT32_C(0x4ff2bf00)
#define HEAP       UINT32_C(0x4ff30688)
#define PAGES      UINT32_C(0x4fff8000)
#define STATE      UINT32_C(0x4ff2f1c0)
#define STACK      UINT32_C(0x40018000)
#define NODE_OUT   UINT32_C(0x40021000)
#define RETURN_PC  UINT32_C(0x40000000)

typedef enum { START, TABLES, SETUP, DISCOVER, LOOKUP, PUBLISH } stage_t;

typedef struct {
    const uint8_t (*id)[8];
    unsigned resets, reads;
    uint16_t reset_mask;
} nand_bus_t;

typedef struct {
    s5l8920_t board;
    s5l8920_fmi_t fmi[2];
    nand_bus_t bank[2];
    n88_nand_report_t result;
    uint32_t tree_size, disk, stores;
    stage_t stage;
    bool stopped;
} discovery_t;

static bool within(uint32_t address, unsigned size, uint32_t base, uint32_t length) {
    return address >= base && size <= length && address - base <= length - size;
}

static uint8_t *ram(discovery_t *d, uint32_t address) {
    return d->board.ram + (address - S5L8920_RAM_BASE);
}

static uint32_t load(const uint8_t *p, unsigned size) {
    uint32_t v = 0;
    for (unsigned i = 0; i < size; ++i) v |= (uint32_t)p[i] << (i * 8);
    return v;
}

/* Limit the publisher to the original disk properties. No unrecognized
 * store, duplicate word, size change or populated field is accepted. */
static bool fields(discovery_t *d, const uint8_t *tree) {
    static const char *const name[] = {
        "device-readid", "#ce", "ce-bitmap", "#databus", "#ce-blocks",
        "#block-pages", "#page-bytes", "#spare-bytes", "#die-ce", "bbt-format",
        "vendor-type", "ecc-threshold", "ecc-correctable", "read-setup-clks",
        "read-hold-clks", "read-dccycle-clks", "write-setup-clks", "write-hold-clks",
        "meta-per-logical-page", "valid-meta-per-logical-page", "logical-page-size",
        "toggle-device", "ppn-device", "retire-on-invalid-refresh"
    };
    dt_t dt;
    dt_node_t root, disk;
    if (dt_parse(tree, d->tree_size, &dt, &root) != DT_OK ||
        dt_path(&dt, &root, "arm-io/flash-controller0/disk", &disk) != DT_OK) return false;
    d->disk = N88_TREE_PA + (uint32_t)disk.offset;
    unsigned words = 0;
    for (unsigned i = 0; i < sizeof name / sizeof name[0]; ++i) {
        const uint8_t *p;
        uint32_t size;
        if (dt_property(&dt, &disk, name[i], &p, &size) != DT_OK ||
            size != (i ? 4u : 8u)) return false;
        for (unsigned j = 0; j < size; j += 4) {
            if (words >= N88_NAND_WORDS || load(p + j, 4)) return false;
            d->result.offset[words++] = (uint32_t)(p - tree) + j;
        }
    }
    return words == N88_NAND_WORDS;
}

static bool mmio(uint32_t a, unsigned n) {
    if (within(a, n, 0xbf100200, 0x28) || within(a, n, S5L8920_PLL_BASE, 112) ||
        within(a, n, S5L8920_CLOCK_GATE_BASE + 4 * S5L8920_FMI_GATE, 8)) return true;
    for (unsigned i = 0; i < 3; ++i)
        if (within(a, n, S5L8920_VIC_BASE + i * 0x10000, 0x1000)) return true;
    for (unsigned i = 0; i < 2; ++i)
        if (within(a, n, S5L8920_FMI_BASE + i * S5L8920_FMI_STRIDE, 0x1000)) return true;
    return false;
}

static bool failed(void *context) {
    discovery_t *d = context;
    return d->stopped || d->board.bus_failure.reason;
}

static uint32_t read_at(discovery_t *d, uint32_t a, unsigned n) {
    if (failed(d)) return 0;
    if (n == 4 && !(a & 3) && mmio(a, n)) return d->board.bus.read32(&d->board, a);
    /* The alternate-mode pointer is carried from scratch, never a valid
     * input to the non-toggle, non-PPN disk publisher. */
    if (d->stage == PUBLISH && a < STATE + 0x78 && (uint64_t)a + n > STATE + 0x74)
        d->stopped = true;
    else if (within(a, n, IMAGE, PAGES + 0x4000 - IMAGE) ||
             within(a, n, STACK - 4096, 4096) || within(a, n, NODE_OUT, 4) ||
             within(a, n, N88_TREE_PA, d->tree_size)) return load(ram(d, a), n);
    d->stopped = true;
    return 0;
}

static bool writable(discovery_t *d, uint32_t a, unsigned n) {
    if (within(a, n, STACK - 4096, 4096) || within(a, n, HEAP, PAGES - HEAP)) return true;
    if (d->stage == START) return within(a, n, BSS, HEAP - BSS);
    if (d->stage == TABLES)
        return within(a, n, PAGES, 0x4000) || (n == 4 && a == IMAGE + 0x2b4b0);
    if (d->stage == LOOKUP) return a == NODE_OUT && n == 4;
    if (d->stage == PUBLISH && n == 4) {
        for (unsigned i = 0; i < N88_NAND_WORDS; ++i) {
            if (a != N88_TREE_PA + d->result.offset[i]) continue;
            if (d->stores & (1u << i)) return false;
            d->stores |= 1u << i;
            return true;
        }
    }
    if (d->stage != SETUP && d->stage != DISCOVER) return false;
    if (within(a, n, BSS, HEAP - BSS) || within(a, n, IMAGE + 0x2b310, 0x1b0))
        return true;
    if (n != 4) return false;
    if (d->stage == SETUP)
        return a == IMAGE + 0x2b2d0 || a == IMAGE + 0x2b2d4 ||
               a == IMAGE + 0x2b308 || a == IMAGE + 0x2b30c;
    return a == IMAGE + 0x2b300 || a == IMAGE + 0x2b304 || a == IMAGE + 0x2b2f0;
}

static void write_at(discovery_t *d, uint32_t a, unsigned n, uint32_t v) {
    if (failed(d)) return;
    if (n == 4 && !(a & 3) && mmio(a, n) && !within(a, n, S5L8920_PLL_BASE, 112)) {
        d->board.bus.write32(&d->board, a, v);
        return;
    }
    if (!writable(d, a, n)) {
        d->stopped = true;
        return;
    }
    uint8_t *p = ram(d, a);
    for (unsigned i = 0; i < n; ++i) p[i] = (uint8_t)(v >> (8 * i));
}

#define ACCESSORS(bits) \
static uint##bits##_t read##bits(void *ctx, uint32_t a) { \
    return (uint##bits##_t)read_at(ctx, a, (bits) / 8u); \
} \
static void write##bits(void *ctx, uint32_t a, uint##bits##_t v) { \
    write_at(ctx, a, (bits) / 8u, v); \
}
ACCESSORS(8)
ACCESSORS(16)
ACCESSORS(32)

static bool endpoint(void *owner, unsigned chip, uint8_t command, uint8_t address,
                     uint8_t id[8]) {
    nand_bus_t *b = owner;
    if (chip > S5L8920_FMI_NO_CHIP || address) return false;
    if (command == 0xff) {
        b->reset_mask |= (uint16_t)(1u << chip);
        ++b->resets;
        return true;
    }
    if (command != 0x90 || !(b->reset_mask & (1u << chip))) return false;
    memcpy(id, b->id[chip], 8);
    ++b->reads;
    return true;
}

/* The original startup, task scheduler, NAND scanner and tree publisher
 * execute in bounded intervals. The handler at vector 0x18 is reached via
 * the guest's page tables and the board's deadline and VIC. */
static bool run(discovery_t *d, stage_t stage, uint32_t entry, uint32_t stop,
                unsigned limit, uint32_t a, uint32_t b, uint32_t c) {
    arm_cpu_t *cpu = &d->board.cpu;
    d->stage = stage;
    uint32_t masks = ARM_CPSR_I | ARM_CPSR_F;
    if (stage == DISCOVER) masks &= cpu->cpsr;
    cpu->cpsr = ARM_MODE_SVC | masks;
    if (stage != START) {
        cpu->cpsr |= ARM_CPSR_T;
        cpu->r[13] = STACK;
        cpu->r[14] = RETURN_PC | 1u;
    }
    cpu->r[0] = a;
    cpu->r[1] = b;
    cpu->r[2] = c;
    cpu->r[3] = 0;
    cpu->r[15] = IMAGE + entry;
    while (cpu->r[15] != stop) {
        uint32_t pc = cpu->r[15];
        if (!limit-- || (!within(pc, 4, IMAGE, 0x24000) &&
                         !(stage == DISCOVER && within(pc, 4, 0, 0x40)))) return false;
        if (pc == 0x18) ++d->result.irqs;
        if (arm_step(cpu) != ARM_OK || failed(d)) return false;
        ++d->result.steps;
        if (stage == START) continue;
        if (!s5l8920_timebase_clock(&d->board, 1)) return false;
        for (unsigned i = 0; i < 2; ++i)
            if (!s5l8920_fmi_board_service(&d->board, i, endpoint, &d->bank[i])) return false;
    }
    return stop != RETURN_PC || cpu->r[13] == STACK;
}

/* The original scanner treats both bus extremes as empty samples.
 * Check the caller supplied an idle bus for each unselected response. */
static bool empty_id(const uint8_t id[8]) {
    if (*id != 0 && *id != 0xff) return false;
    for (unsigned i = 1; i < 8; ++i) if (id[i] != *id) return false;
    return true;
}

static bool check_population(const discovery_t *d, const n88_nand_inputs_t *inputs) {
    unsigned count = 0, bitmap = 0;
    for (unsigned i = 0; i < 2; ++i) {
        for (unsigned j = 0; j < 8; ++j) {
            const uint8_t *id = inputs->id[i][j];
            if (empty_id(id)) continue;
            if (load(id, 4) != d->result.value[0] || load(id + 4, 4) != d->result.value[1])
                return false;
            ++count;
            bitmap |= 1u << (8 * i + j);
        }
    }
    return count && count == d->result.value[2] && bitmap == d->result.value[3];
}

static bool discover(discovery_t *d, const n88_nand_inputs_t *inputs, const uint8_t *iboot,
                     const uint8_t *llb, const uint8_t *tree, const arm_a8_config_t *config) {
    arm_bus_t bus = {
        .ctx = d, .read8 = read8, .read16 = read16, .read32 = read32,
        .write8 = write8, .write16 = write16, .write32 = write32,
        .access_failed = failed
    };
    n88_clock_report_t clocks;
    arm_cpu_t *cpu = &d->board.cpu;
    if (!n88_llb_clock_init(&d->board, llb, config, &clocks) ||
        !arm_reset_cortex_a8(cpu, &bus, config)) return false;
    for (unsigned i = 0; i < 2; ++i) {
        d->bank[i].id = inputs->id[i];
        if (!s5l8920_fmi_init(&d->fmi[i]) ||
            !s5l8920_fmi_attach(&d->board, i, &d->fmi[i])) return false;
    }
    memcpy(ram(d, IMAGE), iboot, N88_IBOOT_SIZE);
    memcpy(ram(d, N88_TREE_PA), tree, d->tree_size);
    memset(ram(d, BSS), 0xa5, PAGES + 0x4000 - BSS);
    memset(ram(d, STACK - 4096), 0xa5, 4096);
    /* Banked stacks, BSS clearing, page tables and the clock reader. */
    if (!run(d, START, 0xb0, IMAGE + 0x194, 10000, 0, 0, 0)) return false;
    for (uint32_t addr = BSS; addr < HEAP; ++addr) if (*ram(d, addr)) return false;
    cpu->r[4] = 0;
    if (!run(d, TABLES, 0x15cf0, IMAGE + 0x15d24, 100000, 0, 0, 0) ||
        !run(d, SETUP, 0x13b40, RETURN_PC, 100000, 0, 0, 0)) return false;
    for (unsigned i = 0; i < 28; ++i)
        if (load(ram(d, IMAGE + 0x2eacc + 4 * i), 4) != clocks.hz[i]) return false;
    /* Allocator, idle task, interrupt setup and the complete cold wrapper. */
    if (!run(d, SETUP, 0x14320, IMAGE + 0x14344, 100000, 0, 0, 0) ||
        !run(d, SETUP, 0x14714, RETURN_PC, 100000, 0, 0, 0) ||
        !run(d, SETUP, 0x13344, IMAGE + 0x1334e, 10000, 0, 0, 0) ||
        !run(d, DISCOVER, 0x2134, RETURN_PC, 5000000, 0, 0, 0) || cpu->r[0] ||
        *ram(d, IMAGE + 0x2c960) != 1 || !d->result.irqs) return false;
    for (unsigned i = 0; i < 2; ++i) {
        d->result.resets[i] = d->bank[i].resets;
        d->result.reads[i] = d->bank[i].reads;
        if (d->bank[i].resets != 16 || d->bank[i].reads != 16 ||
            d->fmi[i].bytes_latched != 128 || d->fmi[i].pending || d->fmi[i].status ||
            d->fmi[i].selected) return false;
    }
    /* Only the observed ordinary (non-toggle, non-PPN) publisher is
     * supported. Register the original tree, look up its disk and publish. */
    if (*ram(d, IMAGE + 0x2f1b0) || *ram(d, IMAGE + 0x2f1b4) ||
        !run(d, SETUP, 0xcb08, RETURN_PC, 100000, N88_TREE_PA, 0, 0) || cpu->r[0] ||
        !run(d, LOOKUP, 0xcba4, RETURN_PC, 1000000, 0, IMAGE + 0x2640d, NODE_OUT) ||
        cpu->r[0] != 1 || load(ram(d, NODE_OUT), 4) != d->disk ||
        !run(d, PUBLISH, 0x16974, RETURN_PC, 1000000, d->disk, 0, 0) ||
        d->stores != (1u << N88_NAND_WORDS) - 1u) return false;
    for (unsigned i = 0; i < N88_NAND_WORDS; ++i)
        d->result.value[i] = load(ram(d, N88_TREE_PA + d->result.offset[i]), 4);
    return !failed(d) && check_population(d, inputs);
}

bool n88_nand_discover(const n88_nand_inputs_t *inputs, const uint8_t *iboot,
                       const uint8_t *llb, const uint8_t *tree, size_t length,
                       const arm_a8_config_t *config, n88_nand_report_t *report) {
    if (!inputs || !iboot || !llb || !tree || !length || length > N88_TREE_CAPACITY ||
        !config || !report || !empty_id(inputs->id[0][8]) || !empty_id(inputs->id[1][8]))
        return false;
    discovery_t *d = calloc(1, sizeof *d);
    if (!d) return false;
    d->tree_size = (uint32_t)length;
    bool ok = fields(d, tree) && s5l8920_init(&d->board) &&
              discover(d, inputs, iboot, llb, tree, config);
    if (ok) *report = d->result;
    s5l8920_free(&d->board);
    free(d);
    return ok;
}
