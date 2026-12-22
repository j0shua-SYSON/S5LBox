/*
 * S5LBox - guarded N88 handoff in fresh S5L8920 RAM.
 *
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 */
#include "n88_handoff.h"
#include "devicetree.h"

#include <stdlib.h>
#include <string.h>

#define PRAM_PA UINT32_C(0x4fffc000)
#define PAGE_SIZE_BYTES 4096u

static uint32_t get32(const uint8_t *p) {
    return (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}

static void put32(uint8_t *p, uint32_t value) {
    for (unsigned i = 0; i < 4; ++i) p[i] = (uint8_t)(value >> (8u * i));
}

static void guard_value(void *context, size_t offset, uint32_t size) {
    n88_handoff_t *g = context;
    const uint8_t *value = g->board.ram + (N88_TREE_PA - S5L8920_RAM_BASE) + offset;
    for (uint32_t i = 0; i < size; ++i) if (value[i]) return;
    memset(g->unprepared + offset, 1, size);
}

/* Only install a known, exactly sized placeholder. The restore tree is
 * immutable outside the guest. Reparse by node name to avoid raw offsets. */
static uint8_t *prepare_prefix(n88_handoff_t *g, const dt_t *dt, const dt_node_t *node,
                               const char *key, uint32_t expected, uint32_t length) {
    const uint8_t *value;
    uint32_t size;
    if (dt_property(dt, node, key, &value, &size) != DT_OK || size != expected)
        return NULL;
    size_t offset = (size_t)(value - dt->blob);
    if (!length || length > size || !g->unprepared[offset]) return NULL;
    memset(g->unprepared + offset, 0, length);
    return g->board.ram + (N88_TREE_PA - S5L8920_RAM_BASE) + offset;
}

static uint8_t *prepare(n88_handoff_t *g, const dt_t *dt, const dt_node_t *node,
                        const char *key, uint32_t expected) {
    return prepare_prefix(g, dt, node, key, expected, expected);
}

/* The N88 tree describes a single CPU, PWM unit zero and interrupt
 * specifiers without unit address cells. Retain those exact zero fields.
 * Keep memory/reg as supplied (the boot arguments carry the usable size).
 * Only vram/reg is populated here, from the same reserved range as video. */
static bool configure_resources(n88_handoff_t *g, const dt_t *dt, const dt_node_t *root) {
    static const struct {
        const char *node;
        const char *key;
        uint32_t size;
    } unchanged[] = {
        {"cpus/cpu0", "reg", 4},
        {"cpus", "#size-cells", 4},
        {"memory", "reg", 8},
        {"arm-io/pwm/vibrator", "reg", 4},
        {"arm-io/vic", "#address-cells", 4},
        {"arm-io/vic", "vic-offset", 4},
        {"arm-io/gpio", "#address-cells", 4},
        {"arm-io/i2c0/pmu", "#address-cells", 4}
    };
    dt_node_t node;
    uint32_t cells;
    if (dt_child(dt, root, "cpus", &node) != DT_OK || node.n_children != 1 ||
        dt_property_u32(dt, &node, "#address-cells", &cells) != DT_OK || cells != 1)
        return false;
    for (size_t i = 0; i < sizeof unchanged / sizeof unchanged[0]; ++i) {
        if (dt_path(dt, root, unchanged[i].node, &node) != DT_OK ||
            !prepare(g, dt, &node, unchanged[i].key, unchanged[i].size)) return false;
    }
    if (dt_child(dt, root, "vram", &node) != DT_OK) return false;
    uint8_t *vram = prepare(g, dt, &node, "reg", 8);
    if (!vram) return false;
    put32(vram, N88_VIDEO_PA);
    put32(vram + 4, PRAM_PA - N88_VIDEO_PA);
    return true;
}

/* Nominal rates calculated by the N88 iBoot clock reader from the
 * matching iBSS PLL and divider configuration with a 24 MHz reference.
 * Its updater copies only the first 28 of the 32 property words. */
static bool audio_channels(const dt_t *dt, const dt_node_t *audio) {
    const uint8_t *p;
    uint32_t n;
    if (dt_property(dt, audio, "reg", &p, &n) != DT_OK || n != 16 ||
        get32(p) != 0x4300000 || get32(p + 4) != 0x5000 ||
        get32(p + 8) != 0x4400000 || get32(p + 12) != 0x1000 ||
        dt_property(dt, audio, "dma-channels", &p, &n) != DT_OK || n != 48) return false;
    for (unsigned i = 0; i < 3; ++i, p += 16)
        if (get32(p) != 0x15 + i || get32(p + 4) != 0x84000000u + 4 * i ||
            get32(p + 8) != 0x40002 || get32(p + 12)) return false;
    return true;
}

static bool configure_io(n88_handoff_t *g, const dt_t *dt, const dt_node_t *root,
                         const n88_options_t *options) {
    static const uint32_t rates[] = {
        150000000, 100000000, 100000000,  81000000,
        100000000, 100000000,  54000000, 200000000,
        150000000, 100000000,     50000,         0,
        150000000,         0,  40500000, 600000000,
          1000000,   1000000,   1000000,  24000000,
         40500000,         0,  10800000,  54000000,
        162000000, 200000000,  24000000,  24000000
    };
    dt_node_t io, audio;
    if (dt_child(dt, root, "arm-io", &io) != DT_OK ||
        dt_child(dt, &io, "audio-complex", &audio) != DT_OK) return false;
    if (options && options->audio_routes && (!options->llb || !audio_channels(dt, &audio) ||
        !s5l8920_audio_configure_routes(&g->board, 3))) return false;
    uint8_t *array = prepare_prefix(g, dt, &io, "clock-frequencies", 128, sizeof rates);
    uint8_t *usb = prepare(g, dt, &io, "usbphy-frequency", 4);
    uint8_t *ref = prepare(g, dt, &audio, "ncoref-frequency", 4);
    if (!array || !usb || !ref) return false;
    const uint32_t *selected = rates;
    if (options && options->llb) {
        /* The LLB must agree with the independent iBoot rate calculation
         * before any result is used as a kernel input. */
        if (memcmp(g->clocks.hz, rates, sizeof rates)) return false;
        selected = g->clocks.hz;
    }
    for (size_t i = 0; i < sizeof rates / sizeof rates[0]; ++i)
        put32(array + i * 4, selected[i]);
    put32(usb, selected[27]);
    put32(ref, 162000000); /* PLL1 rate from the separate index 15 getter. */
    if (options && options->chip_b5) {
        uint8_t *revision = prepare(g, dt, &io, "chip-revision", 4);
        if (!revision) return false;
        put32(revision, 0x15);
    }
    return true;
}

static bool configure_tree(n88_handoff_t *g, size_t length, const n88_options_t *options) {
    static const struct {
        const char *name;
        uint32_t hz;
    } clocks[] = {
        {"timebase-frequency",   24000000},
        {"fixed-frequency",      24000000},
        {"bus-frequency",       100000000},
        {"peripheral-frequency",100000000},
        {"memory-frequency",    200000000},
        {"clock-frequency",     600000000}
    };
    static const char model[] = "iPhone2,1";
    static const char compatible[] = "N88AP\0iPhone2,1\0AppleARM";
    static const char version[] = "iBoot-1537.9.55";
    dt_t dt;
    dt_node_t root, cpu, chosen, pram;
    const uint8_t *v;
    uint32_t n;
    if (dt_parse(g->board.ram + (N88_TREE_PA - S5L8920_RAM_BASE), length,
                 &dt, &root) != DT_OK ||
        dt_property(&dt, &root, "model", &v, &n) != DT_OK ||
        n != sizeof model || memcmp(v, model, n) ||
        dt_property(&dt, &root, "compatible", &v, &n) != DT_OK ||
        n != sizeof compatible || memcmp(v, compatible, n) ||
        dt_path(&dt, &root, "cpus/cpu0", &cpu) != DT_OK ||
        dt_child(&dt, &root, "chosen", &chosen) != DT_OK ||
        dt_child(&dt, &root, "pram", &pram) != DT_OK ||
        dt_visit_values(&dt, guard_value, g) != DT_OK ||
        !configure_resources(g, &dt, &root) ||
        !configure_io(g, &dt, &root, options)) return false;

    /* N88 LLB clock and selector programming, propagated by the matching
     * iBoot getters. These describe frequencies, not a running oscillator. */
    for (size_t i = 0; i < sizeof clocks / sizeof clocks[0]; ++i) {
        uint8_t *field = prepare(g, &dt, &cpu, clocks[i].name, 4);
        if (!field) return false;
        put32(field, clocks[i].hz);
    }
    uint8_t *fw = prepare(g, &dt, &chosen, "firmware-version", 256);
    uint8_t *reg = prepare(g, &dt, &pram, "reg", 8);
    if (!fw || !reg || !prepare(g, &dt, &chosen, "debug-enabled", 4)) return false;
    memcpy(fw, version, sizeof version);
    put32(reg, PRAM_PA);
    put32(reg + 4, S5L8920_RAM_BASE + S5L8920_RAM_SIZE - PRAM_PA);
    if (options && options->has_die) {
        /* N88 iBoot publishes the die words verbatim and rearranges
         * fields from their low 42 bits for unique-chip-id. */
        uint32_t low = options->die_low, high = options->die_high;
        uint64_t unique = ((uint64_t)(low & 0x1fffffu) << 21) |
                          (((low >> 21) & 31u) << 16) | ((low >> 26) << 2) |
                          ((high & 0x3fcu) << 6) | (high & 3u);
        uint8_t *die = prepare(g, &dt, &chosen, "die-id", 8);
        uint8_t *chip = prepare(g, &dt, &chosen, "chip-id", 4);
        uint8_t *id = prepare(g, &dt, &chosen, "unique-chip-id", 8);
        if (!die || !chip || !id ||
            !s5l8920_chipid_configure(&g->board, 8, low) ||
            !s5l8920_chipid_configure(&g->board, 12, high)) return false;
        put32(die, low);
        put32(die + 4, high);
        put32(chip, 0x8920);
        put32(id, (uint32_t)unique);
        put32(id + 4, (uint32_t)(unique >> 32));
        if (options->swi_vcores) {
            dt_node_t pmu;
            if (dt_path(&dt, &root, "arm-io/i2c0/pmu", &pmu) != DT_OK) return false;
            uint8_t *table = prepare(g, &dt, &pmu, "swi-vcores", 12);
            if (!table) return false;
            /* N88 iBoot selects millivolts from CHIPID[12] bits 21:16.
             * An all-zero selector has a separate fallback pair. */
            uint32_t bin = (high >> 16) & 63u;
            put32(table, bin ? 975u + 25u * (bin & 7u) : 1125u);
            put32(table + 4, 1200u);
            put32(table + 8, bin ? 1175u + 25u * (bin >> 3) : 1350u);
        }
    }
    if (options && options->zero_backlight) {
        dt_node_t light;
        if (dt_child(&dt, &root, "backlight", &light) != DT_OK ||
            !prepare(g, &dt, &light, "display-backlight-calibration", 4)) return false;
    }
    if (options && options->has_product_id) {
        dt_node_t product;
        if (dt_child(&dt, &root, "product", &product) != DT_OK) return false;
        uint8_t *id = prepare(g, &dt, &product, "product-id", N88_PRODUCT_ID_SIZE);
        if (!id) return false;
        memcpy(id, options->product_id, N88_PRODUCT_ID_SIZE);
    }
    if (options && options->nor_erased && !options->nor_empty_banks) return false;
    if (options && options->nor_empty_banks && !options->empty_config) return false;
    if (options && options->empty_config) {
        /* Missing SrNm/SwBh records leave the original fields untouched.
         * NVRAM is a freshly formatted bank, not an all-zero buffer. */
        if (!prepare(g, &dt, &root, "serial-number", 32) ||
            !prepare(g, &dt, &chosen, "software-behavior", 16)) return false;
        uint8_t *bank = prepare(g, &dt, &chosen, "nvram-proxy-data", S5L8920_NVRAM_PROXY_SIZE);
        if (!bank || !s5l8920_build_empty_nvram_proxy(bank, S5L8920_NVRAM_PROXY_SIZE))
            return false;
        if (options->nor_empty_banks) {
            /* CHRP uses two banks at the end of the 1 MiB array.
             * Copy the prepared bytes now, before the guest can edit RAM. */
            g->spi0_storage = malloc(SST25VF080B_SIZE);
            if (!g->spi0_storage) return false;
            if (options->nor_erased) {
                memset(g->spi0_storage + 0xfa000, 0xff, 0x2000);
                g->nor_erased = true;
            }
            memcpy(g->spi0_storage + 0xfc000, bank, S5L8920_NVRAM_PROXY_SIZE);
            memcpy(g->spi0_storage + 0xfe000, bank, S5L8920_NVRAM_PROXY_SIZE);
        }
    }
    if (options && options->nand) {
        /* The publisher resolved all 24 names against this exact tree.
         * The caller discards the board if any field is no longer blank. */
        for (unsigned i = 0; i < N88_NAND_WORDS; ++i) {
            uint32_t offset = g->nand.offset[i];
            if (length < 4 || offset > length - 4) return false;
            for (unsigned j = 0; j < 4; ++j)
                if (!g->unprepared[offset + j]) return false;
            put32(g->board.ram + (N88_TREE_PA - S5L8920_RAM_BASE) + offset, g->nand.value[i]);
            memset(g->unprepared + offset, 0, 4);
        }
    }
    if (options && options->nand_ordinary) {
        /* The ordinary disk publisher leaves the optional differential
         * settings, PPN metadata and these layout hints unchanged. Accept
         * only the fields consumed by the configuration and storage readers.
         * A zero feature-list length leaves its payload unavailable. */
        static const char *const unchanged[] = {
            "enable-diff-dqs", "enable-diff-re", "enable-vref",
            "ppn-ftl-ver", "ppn-spec-version", "blocks-cau", "caus-ce",
            "slc-pages", "mlc-pages", "match-oddeven-caus",
            "cau-bits", "page-bits", "block-bits", "max-transaction-size"
        };
        dt_node_t disk;
        uint32_t toggle, ppn;
        if (!options->nand ||
            dt_path(&dt, &root, "arm-io/flash-controller0/disk", &disk) != DT_OK ||
            dt_property_u32(&dt, &disk, "toggle-device", &toggle) != DT_OK || toggle ||
            dt_property_u32(&dt, &disk, "ppn-device", &ppn) != DT_OK || ppn ||
            !prepare_prefix(g, &dt, &disk, "ppn-features", 40, 4)) return false;
        for (unsigned i = 0; i < sizeof unchanged / sizeof unchanged[0]; ++i)
            if (!prepare(g, &dt, &disk, unchanged[i], 4)) return false;
    }
    if (options && options->has_seed) {
        uint8_t *field = prepare(g, &dt, &chosen, "random-seed", 2);
        if (!field) return false;
        field[0] = (uint8_t)options->seed;
        field[1] = (uint8_t)(options->seed >> 8);
    }
    return true;
}

static void configure_args(n88_handoff_t *g, uint32_t length) {
    /* 10B500 revision 1, version 5. Reserve the tree, three RGB surfaces
     * and 16 KiB of persistent RAM. No scanout is implied by the layout. */
    uint8_t *args = g->board.ram + (N88_ARGS_PA - S5L8920_RAM_BASE);
    put32(args, 1u | (5u << 16));
    put32(args + 0x04, N88_KERNEL_VA);
    put32(args + 0x08, S5L8920_RAM_BASE);
    put32(args + 0x0c, N88_VIDEO_PA - S5L8920_RAM_BASE);
    put32(args + 0x10, N88_TREE_PA + N88_TREE_CAPACITY);
    put32(args + 0x14, N88_VIDEO_PA);
    put32(args + 0x18, 1);
    put32(args + 0x1c, 1280);
    put32(args + 0x20, 320);
    put32(args + 0x24, 480);
    put32(args + 0x28, 32);
    put32(args + 0x30, N88_KERNEL_VA + (N88_TREE_PA - S5L8920_RAM_BASE));
    put32(args + 0x34, length);
    args[0x38] = ' '; /* Normal empty option string with iBoot's trailing space. */
}

static uint32_t physical(const n88_handoff_t *g, uint32_t address) {
    if (g->board.ram_boot_window && address < S5L8920_RAM_BOOT_WINDOW)
        return S5L8920_RAM_BASE + address;
    return address;
}

static bool failed(void *ctx) {
    n88_handoff_t *g = ctx;
    return g->blocked_address || arm_bus_access_failed(&g->board.bus);
}

static bool permit_read(n88_handoff_t *g, uint32_t address, unsigned size) {
    if (failed(g)) return false;
    uint32_t first = physical(g, address);
    if ((uint64_t)first + size <= N88_ARGS_PA || first >= N88_TREE_PA + N88_TREE_CAPACITY)
        return true;
    for (unsigned i = 0; i < size; ++i) {
        uint32_t at = first + i;
        uint32_t offset = at - N88_ARGS_PA;
        if ((offset >= 0x2cu && offset < 0x30u) ||
            (offset >= 0x138u && offset < PAGE_SIZE_BYTES) ||
            (at - N88_TREE_PA < N88_TREE_CAPACITY && g->unprepared[at - N88_TREE_PA])) {
            g->blocked_address = at;
            return false;
        }
    }
    return true;
}

#define N88_ACCESS(bits) \
static uint##bits##_t read##bits(void *ctx, uint32_t address) { \
    n88_handoff_t *g = ctx; \
    if (!permit_read(g, address, (bits)/8u)) return 0; \
    return g->board.bus.read##bits(g->board.bus.ctx, address); \
} \
static void write##bits(void *ctx, uint32_t address, uint##bits##_t value) { \
    n88_handoff_t *g = ctx; \
    if (!failed(g)) g->board.bus.write##bits(g->board.bus.ctx, address, value); \
}
N88_ACCESS(8)
N88_ACCESS(16)
N88_ACCESS(32)

static uint8_t *plain_ram(void *ctx, uint32_t address, uint32_t length) {
    n88_handoff_t *g = ctx;
    uint32_t p = physical(g, address);
    /* A fast pointer could bypass a later guarded load. Withhold both
     * regions even for a request for a currently prepared field. */
    if (failed(g) || (p < N88_TREE_PA + N88_TREE_CAPACITY &&
                      (uint64_t)p + length > N88_ARGS_PA)) return NULL;
    return g->board.bus.host_ram(g->board.bus.ctx, address, length);
}

/* Apply the halfword table as aligned word writes, in the same order as
 * the LLB initializer at 0x84001078. The levels are separate observations,
 * never inferred from the data bit in an input or disabled control. */
static bool configure_gpio(s5l8920_t *board, const n88_gpio_t *gpio) {
    for (unsigned i = 0; i < S5L8920_GPIO_PIN_COUNT; ++i) {
        uint32_t word = gpio->controls[2 * i] | ((uint32_t)gpio->controls[2 * i + 1] << 8);
        board->bus.write32(board->bus.ctx, S5L8920_GPIO_BASE + 4 * i, word);
        if (arm_bus_access_failed(&board->bus)) return false;
        uint8_t level = gpio->levels[i];
        if (level == 0xff) continue;
        if (level > 1) return false;
        if (word & 0x200) {
            if ((word & 0x6e) == 2 || !s5l8920_gpio_input(board, i, level != 0))
                return false;
        } else if (!s5l8920_gpio_inactive_readback(board, i, level != 0)) {
            return false;
        }
    }
    return true;
}

static bool configure_dart(s5l8920_t *board, const n88_dart_inputs_t *inputs) {
    for (unsigned bank = 0; bank < S5L8920_DART_COUNT; ++bank) {
        s5l8920_dart_t *d = &board->dart[bank];
        const uint8_t *p = inputs->bank[bank];
        uint32_t mask = get32(p + 12);
        if (mask >> S5L8920_DART_SEGMENTS ||
            !s5l8920_dart_configure(d, get32(p), get32(p + 4), get32(p + 8))) return false;
        for (unsigned i = 0; i < S5L8920_DART_SEGMENTS; ++i) {
            uint32_t sample = get32(p + 16 + 4 * i);
            if (mask & (1u << i)) {
                if (!s5l8920_dart_table_input(d, i, sample)) return false;
            } else if (sample) return false;
        }
    }
    return true;
}

bool n88_pmu_add_rail(n88_pmu_inputs_t *pmu, uint8_t reg, uint8_t value) {
    if (!pmu || pmu->rail_count >= S5L8920_PMU_VOLTAGE_REGISTERS ||
        !(reg == 0x14 || reg == 0x23 || (reg >= 0x2c && reg <= 0x2f))) return false;
    for (unsigned i = 0; i < pmu->rail_count; ++i)
        if (pmu->rails[i].reg == reg) return false;
    pmu->rails[pmu->rail_count].reg = reg;
    pmu->rails[pmu->rail_count++].value = value;
    return true;
}

static bool configure_rails(n88_handoff_t *g) {
    const n88_pmu_inputs_t *p = &g->pmu_inputs;
    for (unsigned i = 0; i < p->rail_count; ++i) {
        uint8_t reg = p->rails[i].reg;
        for (unsigned j = 0; j < i; ++j)
            if (p->rails[j].reg == reg) return false;
        if (!s5l8920_pmu_voltage_configure(&g->board, reg, p->rails[i].value)) return false;
    }
    return true;
}

static bool configure_sensors(n88_handoff_t *g, const n88_options_t *options) {
    uint8_t eeprom[AK8973_EEPROM_SIZE] = {0};
    if (options->has_trim) memcpy(eeprom + 4, options->trim, sizeof options->trim);
    /* N88 iBoot at 0x4ff04e24 writes zero to the auxiliary byte. The
     * kernel uses this prior configuration without writing it again. */
    g->board.bus.write8(g->board.bus.ctx, S5L8920_I2C_BASE + 0x14, 0);
    return !arm_bus_access_failed(&g->board.bus) &&
           lis331dl_init(&g->accelerometer, true, 1000000) &&
           ak8973_init(&g->compass, true, false, eeprom, options->has_trim ? 0x70 : 0);
}

static bool configure_display(n88_handoff_t *g, size_t length, const n88_options_t *options,
                              const arm_a8_config_t *a8) {
    if (!options->display_iboot) return !options->readback && !options->panel_identity;
    n88_panel_setup_t panel = {0};
    if (options->panel_identity) {
        uint8_t *tree = g->board.ram + (N88_TREE_PA - S5L8920_RAM_BASE);
        dt_t dt;
        dt_node_t root, lcd;
        if (!options->readback || !options->gpio ||
            dt_parse(tree, length, &dt, &root) != DT_OK ||
            dt_path(&dt, &root, "arm-io/mipi-dsim/lcd", &lcd) != DT_OK) return false;
        uint8_t *id = prepare(g, &dt, &lcd, "lcd-panel-id", 4);
        uint8_t *raw = prepare_prefix(g, &dt, &lcd, "raw-panel-id", 16, PINOT_PANEL_ID_BYTES);
        if (!id || !raw) return false;
        panel = (n88_panel_setup_t){
            .identity = options->panel_identity, .tree = N88_TREE_PA, .length = (uint32_t)length,
            .node = N88_TREE_PA + (uint32_t)lcd.offset, .id = N88_TREE_PA + (uint32_t)(id - tree),
            .raw = N88_TREE_PA + (uint32_t)(raw - tree)
        };
    }
    return n88_display_init(&g->display, &g->board, options->display_iboot, a8, options->readback,
                            options->panel_identity ? &panel : NULL);
}

bool n88_handoff_init(n88_handoff_t *g, const uint8_t *tree, size_t length,
                      const n88_options_t *options) {
    static const arm_a8_config_t a8 = {ARM_A8_R3P2, 32, 32, 256};
    if (!g || !tree || !length || length > N88_TREE_CAPACITY) return false;
    if (options) {
        if (!options->has_die && (options->die_low || options->die_high ||
                                  options->swi_vcores)) return false;
        if (options->has_trim && !options->sensors) return false;
        if (!options->has_trim && (options->trim[0] || options->trim[1] || options->trim[2]))
            return false;
        if (options->pmu_saved && !options->pmu_setup) return false;
        const n88_pmu_inputs_t *pmu = &options->pmu_inputs;
        if ((pmu->has_status && !options->pmu_setup) ||
            (!pmu->has_status && (pmu->status || pmu->has_pins))) return false;
        if ((pmu->has_control && !options->pmu_setup) ||
            (!pmu->has_control && pmu->control)) return false;
        if ((pmu->has_reg26 && !options->pmu_setup) ||
            (!pmu->has_reg26 && pmu->reg26)) return false;
        if ((pmu->has_report && !options->pmu_setup) ||
            (!pmu->has_report && pmu->report)) return false;
        if ((pmu->has_saved_name && !options->pmu_saved) ||
            (!pmu->has_saved_name && pmu->saved_name)) return false;
        if ((pmu->saved_mask && !options->pmu_saved) ||
            (pmu->saved_mask >> S5L8920_PMU_SAVED_COUNT)) return false;
        for (unsigned i = 0; i < S5L8920_PMU_SAVED_COUNT; ++i)
            if (!(pmu->saved_mask & (1u << i)) && pmu->saved[i]) return false;
        if (pmu->rail_count > S5L8920_PMU_VOLTAGE_REGISTERS ||
            (pmu->rail_count && !options->pmu_setup)) return false;
        if (!pmu->has_pins)
            for (unsigned i = 0; i < sizeof pmu->pins; ++i)
                if (pmu->pins[i]) return false;
        const n88_pmu0_t *p = &options->pmu0;
        if (options->pmu_setup && p->mode != N88_PMU0_SAMPLE) return false;
        if (p->mode != N88_PMU0_GUARDED && !options->sensors) return false;
        if (p->mode != N88_PMU0_SAMPLE && p->sample) return false;
        if (p->mode != N88_PMU0_GUARDED && p->mode != N88_PMU0_PENDING &&
            p->mode != N88_PMU0_SAMPLE) return false;
    }
    n88_nand_report_t nand = {0};
    if (options && (options->nand || options->nand_iboot) &&
        !n88_nand_discover(options->nand, options->nand_iboot, options->llb, tree, length,
                           &a8, &nand)) return false;
    if (!s5l8920_init(&g->board)) return false;
    g->nand = nand;
    if (options) {
        g->pmu0 = options->pmu0;
        g->pmu_inputs = options->pmu_inputs;
        g->pmu_reg26 = options->pmu_inputs.reg26;
        if (g->pmu_inputs.has_saved_name) put32(g->pmu_name, g->pmu_inputs.saved_name);
        g->pmu_setup = options->pmu_setup;
        g->pmu_saved = options->pmu_saved;
    }
    g->bus = (arm_bus_t){
        .ctx = g, .read8 = read8, .read16 = read16, .read32 = read32,
        .write8 = write8, .write16 = write16, .write32 = write32,
        .host_ram = plain_ram, .access_failed = failed
    };
    if (!s5l8920_set_ram_boot_window(&g->board, true) ||
        !s5l8920_load(&g->board, N88_TREE_PA, tree, length) ||
        (options && options->llb &&
         !n88_llb_clock_init(&g->board, options->llb, &a8, &g->clocks)) ||
        !configure_tree(g, length, options) || !configure_rails(g) ||
        (g->pmu_inputs.has_status && !s5l8920_pmu_status_input(&g->board, g->pmu_inputs.status)) ||
        (g->pmu_inputs.has_control && !s5l8920_pmu_control_configure(&g->board, g->pmu_inputs.control)) ||
        (options && options->no_device_keys &&
         !s5l8920_aes_key_disable_configure(&g->board, UINT16_MAX)) ||
        (options && options->audio_routes &&
         !n88_llb_audio_init(&g->board, options->llb, &a8, &g->audio_steps)) ||
        (options && options->gpio && !configure_gpio(&g->board, options->gpio)) ||
        (options && options->dart && !configure_dart(&g->board, options->dart)) ||
        (options && options->sensors && !configure_sensors(g, options)) ||
        (options && !configure_display(g, length, options, &a8)) ||
        !arm_reset_cortex_a8(&g->board.cpu, &g->bus, &a8)) {
        n88_handoff_free(g);
        return false;
    }
    for (unsigned i = 0; i < S5L8920_PMU_SAVED_COUNT; ++i) {
        if ((g->pmu_inputs.saved_mask & (1u << i)) &&
            !s5l8920_pmu_saved_configure(&g->board, S5L8920_PMU_SAVED_REGISTER + i,
                                         g->pmu_inputs.saved[i])) {
            n88_handoff_free(g);
            return false;
        }
    }
    configure_args(g, (uint32_t)length);
    g->board.cpu.r[0] = N88_ARGS_PA;
    return true;
}

bool n88_spi0_attach(n88_handoff_t *g) {
    /* Explicit candidate timings in ns. CE must start high for power-up.
     * WP and HOLD are high, TX/RX thresholds 0/1, undriven MISO high. */
    const sst25vf080b_timing_t timing = {7000, 18000000, 19000000, 20000000, 35000000};
    if (!g || !g->board.ram || g->board.timebase_ticks || g->board.spi_flash[0]) return false;
    if (g->spi0_storage) {
        /* The lower 250 sectors stay unavailable in both configurations. */
        const uint32_t known[SST25VF080B_KNOWN_WORDS] = {
            [7] = g->nor_erased ? 0xfc000000u : 0xf0000000u
        };
        if (!sst25vf080b_init_partial(&g->spi0_flash, g->spi0_storage, SST25VF080B_SIZE,
                                      known, &timing, true, true)) return false;
    } else if (!sst25vf080b_init_unbacked(&g->spi0_flash, &timing, true, true)) {
        return false;
    }
    if (s5l8920_spi_attach_flash(&g->board, 0, &g->spi0_flash, 148, 9, 0, 1, 0xff, 0xff))
        return true;
    memset(&g->spi0_flash, 0, sizeof g->spi0_flash);
    return false;
}

bool n88_sdhc_attach(n88_handoff_t *g, n88_sdhc_mode_t mode) {
    if (!g || !g->board.ram || g->board.timebase_ticks || g->board.sdhc || failed(g) ||
        mode < N88_SDHC_STOPPED || mode > N88_SDHC_CLOCKED ||
        !g->board.clock_gate[S5L8920_SDHC_GATE].configured ||
        (g->board.clock_gate[S5L8920_SDHC_GATE].value & 0x80000000u)) return false;
    if (!s5l8920_sdhc_init(&g->sdhc) || !s5l8920_sdhc_attach(&g->board, &g->sdhc)) return false;
    g->sdhc_mode = mode;
    return true;
}

static bool sdhc_tick(n88_handoff_t *g) {
    s5l8920_t *m = &g->board;
    if (m->sdhc != &g->sdhc || g->sdhc_mode < N88_SDHC_STOPPED ||
        g->sdhc_mode > N88_SDHC_CLOCKED) return false;
    if (g->sdhc.reset_pending) {
        if (!s5l8920_sdhc_board_service(m, g->sdhc_mode != N88_SDHC_STOPPED)) return false;
        if (!g->sdhc.reset_pending) ++g->sdhc_resets;
    }
    if ((g->sdhc.clock_control & 1u) && !g->sdhc.clock_stable) {
        if (!s5l8920_sdhc_clock_board_service(m, g->sdhc_mode == N88_SDHC_CLOCKED)) return false;
        if (g->sdhc.clock_stable) ++g->sdhc_starts;
    }
    return true;
}

bool n88_fmi_attach(n88_handoff_t *g, bool ecc) {
    if (!g || !g->board.ram || g->board.timebase_ticks || failed(g)) return false;
    s5l8920_t *m = &g->board;
    for (unsigned i = 0; i < S5L8920_FMI_COUNT; ++i) {
        unsigned gate = S5L8920_FMI_GATE + i;
        if (m->fmi[i] || !m->clock_gate[gate].configured ||
            (m->clock_gate[gate].value & 0x80000000u) || g->fmi[i].servicing) return false;
    }
    for (unsigned i = 0; i < S5L8920_FMI_COUNT; ++i) {
        s5l8920_fmi_t *f = &g->fmi[i];
        if (!s5l8920_fmi_init(f)) return false;
        if (ecc && (!s5l8920_fmi_ecc_configure(f, g->ecc[i], N88_FMI_ECC_WORDS) ||
                    !s5l8920_fmi_ecc_pending_configure(f))) return false;
        if (!s5l8920_fmi_attach(m, i, f)) return false;
    }
    return true;
}

bool n88_iop_attach(n88_handoff_t *g) {
    if (!g || !g->board.ram || g->board.timebase_ticks || g->iop || g->board.iop) return false;
    n88_iop_t *p = calloc(1, sizeof *p);
    if (!p) return false;
    s5l8920_iop_init(&p->core);
    if (!s5l8920_iop_ram_configure(&p->core, S5L8920_RAM_SIZE) ||
        !s5l8920_iop_cache_configure(&p->core, p->lines, N88_IOP_CACHE_LINES) ||
        !s5l8920_iop_vic_configure(&p->core) || !s5l8920_iop_timer_configure(&p->core) ||
        /* Match the direct RAM exclusion in plain_ram(). */
        !s5l8920_iop_attach_guarded(&g->board, &p->core, N88_ARGS_PA,
                                     N88_TREE_PA + N88_TREE_CAPACITY - N88_ARGS_PA)) {
        free(p);
        return false;
    }
    g->iop = p;
    return true;
}

bool n88_swi_attach(n88_handoff_t *g) {
    /* Explicit nonbusy inputs, 77 divided clocks to receiver eligibility.
     * No request can complete without an actual receiver. */
    const s5l8920_swi_input_t input = {77, 0, 0};
    if (!g || !g->board.ram || g->board.timebase_ticks || g->board.swi ||
        !g->board.clock_gate[S5L8920_SWI_GATE].configured) return false;
    return s5l8920_swi_configure(&g->swi, &input) && s5l8920_swi_attach(&g->board, &g->swi);
}

static bool sensors_tick(n88_handoff_t *g, unsigned ns) {
    s5l8920_t *m = &g->board;
    const s5l8920_i2c_t *i = &m->i2c[0];
    if (g->accelerometer.reboot_remaining && !lis331dl_advance(&g->accelerometer, ns))
        return false;
    if ((g->compass.powerdown_remaining || g->compass.eeprom_remaining) &&
        !ak8973_advance(&g->compass, ns)) return false;
    if (!i->active) return true;
    if (i->sequence != g->i2c0_sequence) {
        /* First tick observing the request. At 400 kHz each byte needs
         * nine bit clocks, or 540 ticks, including ACK. Random reads
         * send the slave address twice. No responder at address 1f. */
        g->i2c0_sequence = i->sequence;
        unsigned bytes = i->address == 0x1f ? 1u : i->length + (i->write ? 2u : 3u);
        g->i2c0_remaining = 540u * bytes;
        return true;
    }
    if (g->i2c0_remaining && --g->i2c0_remaining) return true;
    if (i->address == 0x1d) {
        if (!s5l8920_lis331dl_service(m, 0, i->sequence, &g->accelerometer)) return false;
        ++g->accel_transfers;
    } else if (i->address == g->compass.address) {
        if (!s5l8920_ak8973_service(m, 0, i->sequence, &g->compass)) return false;
        ++g->compass_transfers;
    } else if (i->address == 0x1f) {
        if (!s5l8920_i2c_complete(m, 0, i->sequence, false, NULL, 0)) return false;
        ++g->address_nacks;
    } else if (i->address == 0x74 && i->subaddress == 0 && !i->write && i->length == 1) {
        if (g->pmu0_sequence) return g->pmu0.mode == N88_PMU0_PENDING &&
                                    g->pmu0_sequence == i->sequence;
        if (g->pmu0.mode == N88_PMU0_PENDING) {
            g->pmu0_sequence = i->sequence;
            return true;
        }
        uint64_t sequence = i->sequence;
        if (g->pmu0.mode != N88_PMU0_SAMPLE ||
            !s5l8920_i2c_complete(m, 0, sequence, true, &g->pmu0.sample, 1)) return false;
        g->pmu0_sequence = sequence;
    } else if (i->address == 0x74 && g->pmu_inputs.has_report && !i->write &&
               i->subaddress == 0x0e && i->length == 1 && !g->pmu_report_sequence) {
        uint64_t sequence = i->sequence;
        if (!s5l8920_i2c_complete(m, 0, sequence, true, &g->pmu_inputs.report, 1)) return false;
        g->pmu_report_sequence = sequence;
    } else if (i->address == 0x74 && g->pmu_inputs.has_control &&
               i->subaddress == S5L8920_PMU_CONTROL_REGISTER) {
        return s5l8920_pmu_control_service(m, i->sequence);
    } else if (i->address == 0x74 && g->pmu_inputs.has_reg26 &&
               i->subaddress == 0x26 && i->length == 1) {
        if (!i->write)
            return s5l8920_i2c_complete(m, 0, i->sequence, true, &g->pmu_reg26, 1);
        /* N88 D1755 setup updates mask 0x34 and bit 3 in separate
         * read-modify-write operations. Preserve all other fields. */
        uint8_t value = i->tx[0], changed = value ^ g->pmu_reg26;
        if ((changed & ~0x34u) && changed != 8) return false;
        if (!s5l8920_i2c_complete(m, 0, i->sequence, true, NULL, 0)) return false;
        g->pmu_reg26 = value;
    } else if (i->address == 0x74 && g->pmu_inputs.has_status && !i->write &&
               i->subaddress == 5 && i->length == 4) {
        return s5l8920_pmu_events_service(m, i->sequence);
    } else if (i->address == 0x74 && g->pmu_inputs.has_pins &&
               i->subaddress == 0x50 && i->length == 8) {
        /* Only a complete external image before the first write. Do not
         * publish it as guest programming or cover a partial write. */
        if (!i->write && !m->pmu_config.pins_programmed)
            return s5l8920_i2c_complete(m, 0, i->sequence, true, g->pmu_inputs.pins, 8);
        return s5l8920_pmu_config_service(m, i->sequence);
    } else if (i->address == 0x74 && g->pmu_setup) {
        if (g->pmu_saved && i->subaddress >= S5L8920_PMU_SAVED_REGISTER &&
            i->subaddress < S5L8920_PMU_SAVED_REGISTER + S5L8920_PMU_SAVED_COUNT)
            return s5l8920_pmu_saved_service(m, i->sequence);
        if (g->pmu_saved && i->subaddress == 0x68 && i->length == 4) {
            /* The boot report reads the four name bytes as a group.
             * Byte reversal and interpretation belong to the guest. */
            if (!i->write)
                return (g->pmu_inputs.has_saved_name || g->pmu_name_written) &&
                       s5l8920_i2c_complete(m, 0, i->sequence, true, g->pmu_name, 4);
            uint8_t name[4];
            memcpy(name, i->tx, sizeof name);
            if (!s5l8920_i2c_complete(m, 0, i->sequence, true, NULL, 0)) return false;
            memcpy(g->pmu_name, name, sizeof name);
            g->pmu_name_written = true;
            return true;
        }
        for (unsigned j = 0; j < g->pmu_inputs.rail_count; ++j)
            if (i->subaddress == g->pmu_inputs.rails[j].reg)
                return s5l8920_pmu_voltage_service(m, i->sequence);
        if (!i->write) return false;
        if (i->subaddress == 9 && i->length == 4)
            return s5l8920_pmu_events_service(m, i->sequence);
        if (i->subaddress == 0x12 && i->length == 2)
            return s5l8920_pmu_config_service(m, i->sequence);
        return false;
    } else {
        return false;
    }
    return true;
}

n88_tick_result_t n88_handoff_tick(n88_handoff_t *g) {
    if (!g || !s5l8920_timebase_clock(&g->board, 1)) return N88_TICK_TIMEBASE;
    s5l8920_t *m = &g->board;
    if (m->iop) {
        if (!g->iop || m->iop != &g->iop->core) return N88_TICK_IOP;
        if (m->iop->running) {
            g->iop->status = s5l8920_iop_board_service(m);
            if (g->iop->status != ARM_OK) return N88_TICK_IOP;
        }
    }
    if (m->sdhc && !sdhc_tick(g)) return N88_TICK_SDHC;
    /* A command that needs a chip, a ready sample or page backing
     * must remain pending if the owner has no such endpoint. */
    for (unsigned i = 0; i < S5L8920_FMI_COUNT; ++i) {
        if (!m->fmi[i]) continue;
        if (m->fmi[i] != &g->fmi[i] || m->fmi[i]->sector_pending) return N88_TICK_FMI;
        const s5l8920_fmi_t *f = m->fmi[i];
        /* The controller accepted a 00/30 read. An absent page owner
         * cannot complete it. Other devices may still progress. */
        if (g->wait_page && f->pending && f->command == 0x3000u && f->control == 0xbu) {
            if (!g->page_wait_since[i]) g->page_wait_since[i] = m->timebase_ticks;
            continue;
        }
        if (f->pending && !s5l8920_fmi_board_service(m, i, NULL, NULL)) return N88_TICK_FMI;
    }
    if (m->swi && (m->swi != &g->swi || !s5l8920_swi_board_source_clock(m, 1))) return N88_TICK_SWI;
    if (!m->dsim && !m->spi_flash[0] && !g->accelerometer.initialized) return N88_TICK_OK;

    /* At 24 MHz, three ticks deliver 41 + 42 + 42 nanoseconds. */
    unsigned ns = m->timebase_ticks % 3 == 1 ? 41 : 42;
    if (m->dsim && (m->dsim != &g->display.controller ||
                    (m->pinot && m->pinot != &g->display.panel) ||
                    !n88_display_tick(m, ns))) return N88_TICK_DISPLAY;
    if (g->accelerometer.initialized && !sensors_tick(g, ns)) return N88_TICK_I2C0;
    if (!m->spi_flash[0]) return N88_TICK_OK;
    if (m->spi_flash[0] != &g->spi0_flash ||
        !sst25vf080b_advance(&g->spi0_flash, ns)) return N88_TICK_SPI0;
    const s5l8920_spi_t *s = &m->spi[0];
    if (!s->control_programmed || s->stopped || !s->tx_count_programmed ||
        !s->rx_count_programmed || !s->tx_words || (!s->busy && !s->tx.count))
        return N88_TICK_OK;
    /* Only the NCLK path observed in early NOR discovery is clocked.
     * Other PCLK ratios and nonzero word delays need separate inputs. */
    if (!(s->config & 0x4000u) || s->word_delay || !m->clock_selector[19].programmed ||
        m->clock_selector[19].value != 0xf01u) return N88_TICK_SPI0;
    size_t count;
    if (!s5l8920_spi_bank_flash_clock(m, 0, true, 1, &count)) return N88_TICK_SPI0;
    g->spi0_bytes += count;
    return N88_TICK_OK;
}

void n88_handoff_free(n88_handoff_t *g) {
    if (!g) return;
    s5l8920_free(&g->board);
    if (!g->board.ram) {
        free(g->iop);
        free(g->spi0_storage);
        memset(g, 0, sizeof *g);
    }
}
