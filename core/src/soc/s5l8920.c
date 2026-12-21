/* N88 RAM, PL192, UART, timebase, GPIO and I2C, separate from S5L8900.
 * Copyright (c) 2026 j0shua-SYSON. MIT licensed. */
#include "s5l8920.h"
#include "lzss.h"
#include <stdlib.h>
#include <string.h>

static void ram_boot_window(s5l8920_t *m, bool enabled) {
    if (m->ram_boot_window != enabled) {
        m->ram_boot_window = enabled;
        arm_mmu_tlb_flush(&m->cpu);
        m->cpu.excl_valid = false;
        m->cpu.a8_excl_size = 0u;
    }
}

static bool usb_address(uint32_t address) {
    return (address>=S5L8920_USB_PHY_BASE && address-S5L8920_USB_PHY_BASE<0x1000u) ||
           (address>=S5L8920_USB_BASE && address-S5L8920_USB_BASE<0x10000u);
}

static bool audio_nco_address(uint32_t address) {
    return address>=S5L8920_AUDIO_NCO_BASE && address-S5L8920_AUDIO_NCO_BASE<12u;
}

static bool audio_gate_open(const s5l8920_t *m) {
    return m->clock_gate[S5L8920_AUDIO_GATE].configured &&
        (m->clock_gate[S5L8920_AUDIO_GATE].value&15u)==15u;
}

bool s5l8920_audio_configure_routes(s5l8920_t *m, unsigned channels) {
    if (!m || !m->ram || (channels!=3u && channels!=4u) ||
        !m->clock_gate[S5L8920_AUDIO_GATE].configured) return false;
    if (m->audio_routing.channels) return m->audio_routing.channels==channels;
    m->audio_routing.channels=(uint8_t)channels;
    return true;
}

static bool audio_route_address(const s5l8920_t *m,uint32_t address) {
    return m->audio_routing.channels &&
        ((address>=S5L8920_AUDIO_AHB_REQUEST && address-S5L8920_AUDIO_AHB_REQUEST<4u) ||
         (address>=S5L8920_AUDIO_APB_BASE && address-S5L8920_AUDIO_APB_BASE<16u));
}

static bool audio_source(uint32_t value,unsigned *source) {
    for (unsigned i=0;i<6u;++i) {
        if (value==(0x10000u|(1u<<i))) {
            *source=i;
            return true;
        }
    }
    return false;
}

static bool audio_route_write(s5l8920_audio_routing_t *r,uint32_t address,uint32_t value) {
    if (address==S5L8920_AUDIO_AHB_REQUEST) {
        /* 7E18 advertises four DMA slots and requests 0xf. In 10B500
         * only three remain on AudioComplex, and both LLB and the
         * driver request 7. No partial mask changes are inferred. */
        if (value!=((1u<<r->channels)-1u)) return false;
        r->requested=(uint8_t)value;
        return true;
    }
    unsigned slot=(address-S5L8920_AUDIO_APB_BASE)/4u, source;
    if (!r->requested || slot>=4u) return false;
    if (r->requested&(1u<<slot)) {
        if (!audio_source(value,&source)) return false;
    } else if (value) return false;
    r->route[slot]=value;
    r->programmed|=(uint8_t)(1u<<slot);
    return true;
}

bool s5l8920_audio_requested_route(const s5l8920_t *m, unsigned slot,
                                   s5l8920_audio_route_t *route) {
    if (!m || !m->ram || !route || slot>=4u) return false;
    const s5l8920_audio_routing_t *r=&m->audio_routing;
    unsigned source;
    if (!(r->programmed&r->requested&(1u<<slot)) ||
        !audio_source(r->route[slot],&source)) return false;
    /* The N88 driver's descriptor groups each I2S source pair on one
     * page and places the four candidate channel words at its start. */
    route->source=source;
    route->fifo_address=0x84500000u+(source/2u)*0x1000u+slot*4u;
    return true;
}

static bool aes_key_disable_address(uint32_t address) {
    return address>=S5L8920_AES_KEY_DISABLE && address-S5L8920_AES_KEY_DISABLE<4u;
}

static bool aes_key_disable_enabled(const s5l8920_t *m) {
    return m->aes_key_disable.configured && m->clock_gate[S5L8920_CDMA_GATE].configured &&
        (m->clock_gate[S5L8920_CDMA_GATE].value&15u)==15u;
}

static bool cdma_address(uint32_t address,bool *aes,uint32_t *offset) {
    *aes=address>=S5L8920_AES_CONTEXT1 && address-S5L8920_AES_CONTEXT1<0x1000u;
    if(*aes) { *offset=address-S5L8920_AES_CONTEXT1;return true; }
    *offset=address-S5L8920_CDMA_BASE;
    return (address>=S5L8920_CDMA_BASE+0x1000u && *offset<0x3000u) ||
        (address>=S5L8920_CDMA_BASE+0x5000u && *offset<0x9000u);
}
static bool cdma_enabled(const s5l8920_t *m) {
    return m->cdma && m->clock_gate[S5L8920_CDMA_GATE].configured &&
        (m->clock_gate[S5L8920_CDMA_GATE].value&15u)==15u;
}

static bool dmc_address(uint32_t address) {
    return address>=S5L8920_DMC_BASE && address-S5L8920_DMC_BASE<0x1000u;
}

static bool iop_address(uint32_t address) {
    return address>=S5L8920_IOP_BASE && address-S5L8920_IOP_BASE<0x1000u;
}
static bool iop_enabled(const s5l8920_t *m) {
    return m->iop && m->clock_gate[S5L8920_IOP_RESET_GATE].configured &&
        m->clock_gate[S5L8920_IOP_DEPENDENCY_GATE].configured &&
        (m->clock_gate[S5L8920_IOP_RESET_GATE].value&0x8000000fu)==15u &&
        (m->clock_gate[S5L8920_IOP_DEPENDENCY_GATE].value&15u)==15u;
}
static bool iop_vic_address(uint32_t address) {
    return address>=S5L8920_IOP_VIC_BASE &&
        (address-S5L8920_IOP_VIC_BASE)/S5L8920_IOP_VIC_STRIDE<S5L8920_IOP_VIC_COUNT &&
        (address-S5L8920_IOP_VIC_BASE)%S5L8920_IOP_VIC_STRIDE<0x1000u;
}

static bool fmi_address(uint32_t address,unsigned *bank,uint32_t *offset) {
    if(address<S5L8920_FMI_BASE)return false;
    uint32_t relative=address-S5L8920_FMI_BASE;
    *bank=relative/S5L8920_FMI_STRIDE;*offset=relative%S5L8920_FMI_STRIDE;
    return *bank<S5L8920_FMI_COUNT && *offset<0x1000u;
}
static bool fmi_enabled(const s5l8920_t *m,unsigned bank) {
    const s5l8920_clock_gate_t *g=&m->clock_gate[S5L8920_FMI_GATE+bank];
    return m->fmi[bank] && g->configured && (g->value&0x8000000fu)==15u;
}
static bool fmi_register_window(uint32_t offset) {
    return offset<8u || (offset>=0xcu && offset<0x14u) || (offset>=0x400u && offset<0x450u) ||
           (offset>=0x808u && offset<0x818u);
}
static bool sdhc_address(uint32_t address) {
    return address>=S5L8920_SDHC_BASE && address-S5L8920_SDHC_BASE<S5L8920_SDHC_SIZE;
}
static bool sdhc_enabled(const s5l8920_t *m) {
    const s5l8920_clock_gate_t *g=&m->clock_gate[S5L8920_SDHC_GATE];
    return m->sdhc && g->configured && (g->value&0x8000000fu)==15u;
}
static bool endpoint_servicing(const s5l8920_t *m) {
    if(m->cdma && m->cdma->servicing)return true;
    for(unsigned bank=0;bank<S5L8920_FMI_COUNT;bank++)
        if(m->fmi[bank] && m->fmi[bank]->servicing)return true;
    return false;
}
static void refresh_iop_fmi_interrupts(s5l8920_t *m) {
    if(!m->iop || !m->iop->vic_configured || m->iop->servicing || endpoint_servicing(m))return;
    /* Closed clocks pause producers, not already latched event levels. */
    for(unsigned bank=0;bank<S5L8920_FMI_COUNT;bank++)
        if(m->fmi[bank])
            (void)s5l8920_iop_fmi_input(m->iop,bank,s5l8920_fmi_irq(m->fmi[bank]));
}
/* Shared control semantics, without either CPU's bus-failure side effects.
 * Validate before resetting a peer; publish the word only after acceptance. */
static bool clock_gate_write(s5l8920_t *m,unsigned index,uint32_t value) {
    if(index>=S5L8920_CLOCK_GATE_COUNT)return false;
    s5l8920_clock_gate_t *gate=&m->clock_gate[index];
    bool iop_reset=m->iop && index==S5L8920_IOP_RESET_GATE;
    s5l8920_fmi_t *fmi=index>=S5L8920_FMI_GATE && index<S5L8920_FMI_GATE+S5L8920_FMI_COUNT?
        m->fmi[index-S5L8920_FMI_GATE]:NULL;
    uint32_t writable=iop_reset || fmi?0x8000000fu:15u;
    if(index==S5L8920_CPU_GATE) {
        writable|=S5L8920_CPU_IDLE_CONTROL;
        /* The N88 performance controller sets both flags with idle enabled
         * and retains the gate mode. No independent writes or clears. */
        const uint32_t setup=S5L8920_CPU_INIT_FLAGS|S5L8920_CPU_IDLE_CONTROL;
        if((value&setup)==setup && !((value^gate->value)&15u))
            writable|=S5L8920_CPU_INIT_FLAGS;
    }
    if(!gate->configured || ((value^gate->value)&~writable) ||
       ((value&15u)!=0u && (value&15u)!=15u) ||
       (iop_reset && !s5l8920_iop_reset_line(m->iop,(value>>31)!=0u)) ||
       (fmi && !s5l8920_fmi_reset_line(fmi,(value>>31)!=0u)))return false;
    gate->value=value;refresh_iop_fmi_interrupts(m);return true;
}

static bool dsim_address(uint32_t address) {
    return address>=S5L8920_DSIM_BASE && address-S5L8920_DSIM_BASE<0x1000u;
}

static bool dsim_enabled(const s5l8920_t *m) {
    return m->dsim && m->clock_gate[S5L8920_DSIM_GATE].configured &&
        (m->clock_gate[S5L8920_DSIM_GATE].value&15u)==15u;
}

static bool swi_address(uint32_t address) {
    return address>=S5L8920_SWI_BASE && address-S5L8920_SWI_BASE<0x1000u;
}
static bool swi_enabled(const s5l8920_t *m) {
    return m->swi && m->clock_gate[S5L8920_SWI_GATE].configured &&
        (m->clock_gate[S5L8920_SWI_GATE].value&15u)==15u;
}

static bool dart_address(uint32_t address, unsigned *bank, uint32_t *offset) {
    if (address<S5L8920_DART_BASE) return false;
    uint32_t relative=address-S5L8920_DART_BASE;
    *bank=relative/S5L8920_DART_STRIDE;
    *offset=relative%S5L8920_DART_STRIDE;
    return *bank<S5L8920_DART_COUNT && *offset<0x1000u;
}

static bool spi_address(uint32_t address, unsigned *bank, uint32_t *offset) {
    if (address<S5L8920_SPI_BASE) return false;
    uint32_t relative=address-S5L8920_SPI_BASE;
    *bank=relative/S5L8920_SPI_STRIDE;
    *offset=relative%S5L8920_SPI_STRIDE;
    return *bank<S5L8920_SPI_COUNT && *offset<0x1000u;
}

static int dmc_index(uint32_t offset) {
    if (offset>=0x0cu && offset<=0x50u) return (int)((offset-0x0cu)/4u);
    if (offset>=0x100u && offset<=0x13cu) return 18+(int)((offset-0x100u)/4u);
    if (offset==0x200u || offset==0x204u) return 34+(int)((offset-0x200u)/4u);
    return -1;
}

static bool dmc_config_access(const s5l8920_dmc_t *dmc) {
    return dmc->state==S5L8920_DMC_CONFIG || dmc->state==S5L8920_DMC_LOW_POWER;
}

static bool dmc_config_value(unsigned index, uint32_t value) {
    static const uint32_t masks[18]={
        UINT32_MAX,0x7fffu,0xfu,3u,0x7fu,0xfu,0xfu,0x3fu,0x3ffu,
        0x3fu,0xfu,7u,7u,0xffu,0xffu,0xffu,0x7ffu,0xfffu
    };
    uint32_t mask=index<18u?masks[index]:(index<34u?0x3ffu:0x1ffffu);
    if (value&~mask) return false;
    if (!index) {
        /* Reject reserved encodings and chips outside the observed pair.
         * Cross-register timing/mode consistency is needed before Go; that
         * command remains refused, so programming cannot start DRAM traffic. */
        return ((value>>21)&3u)<=1u && ((value>>18)&7u)<=4u &&
               ((value>>15)&7u)<=4u && ((value>>3)&7u)<=5u && (value&7u)<=4u;
    }
    /* Only the observed LPDDR, 32-bit configuration is supported. Read delay
     * is the PL340 two-bit field; clock encoding2 is not a supported mode. */
    if (index==16u) return (value&0x1f0u)==0xd0u && (value&3u)!=2u;
    return true;
}

static int usb_control_index(uint32_t address) {
    switch (address) {
    case S5L8920_USB_BASE+0xe00u: return 0;
    case S5L8920_USB_PHY_BASE: return 1;
    case S5L8920_USB_PHY_BASE+4u: return 2;
    case S5L8920_USB_PHY_BASE+8u: return 3;
    case S5L8920_USB_PHY_BASE+0x1cu: return 4;
    case S5L8920_USB_PHY_BASE+0x44u: return 5;
    default: return -1;
    }
}

static bool ram_offset(const s5l8920_t *m, uint32_t address, size_t size,
                        uint32_t *offset) {
    if (!m || !m->ram || size > S5L8920_RAM_SIZE) return false;
    if (address >= S5L8920_RAM_BASE &&
        address - S5L8920_RAM_BASE <= S5L8920_RAM_SIZE - size) {
        *offset = address - S5L8920_RAM_BASE;
        return true;
    }
    if (m->ram_boot_window && address <= S5L8920_RAM_BOOT_WINDOW - size) {
        *offset = address;
        return true;
    }
    return false;
}

static uint8_t *cdma_ram(void *owner,uint32_t address,uint32_t size) {
    s5l8920_t *m=owner;uint32_t offset;
    return size && ram_offset(m,address,size,&offset)?m->ram+offset:NULL;
}
static uint8_t *iop_ram(void *owner,uint32_t address,uint32_t size) {
    /* The controller programs a physical DRAM base, not the AP boot alias. */
    s5l8920_t *m=owner;
    if(m->iop_reserved_size &&
       address<m->iop_reserved_base+m->iop_reserved_size &&
       (uint64_t)address+size>m->iop_reserved_base)return NULL;
    return address>=S5L8920_RAM_BASE?cdma_ram(owner,address,size):NULL;
}

static s5l8920_uart_t *uart_bank(s5l8920_t *m,unsigned bank) {
    return bank?&m->uart_extra[bank-1u]:&m->uart0;
}
static bool decode_uart(uint32_t address,unsigned *bank,uint32_t *offset) {
    if (address<S5L8920_UART0_BASE) return false;
    uint32_t relative=address-S5L8920_UART0_BASE;
    *bank=relative/S5L8920_UART_STRIDE;*offset=relative%S5L8920_UART_STRIDE;
    return *bank<S5L8920_UART_COUNT && *offset<0x1000u;
}

/* Matching DT: three banks, 64 KiB stride, each with a 4 KiB PL192 aperture.
 * DDI0273A 2.3.2 blocking wiring: no acknowledgement is forwarded downstream.
 * Logical levels are propagated without asserting physical timing accuracy. */
static void refresh_interrupts(s5l8920_t *m) {
    for(unsigned channel=S5L8920_CDMA_NAND_FIRST;
        m->cdma && channel<S5L8920_CDMA_NAND_FIRST+S5L8920_CDMA_NAND_COUNT;channel++) {
        unsigned source=S5L8920_CDMA_NAND_IRQ_BASE+channel;
        (void)pl192_set_line(&m->vic[source/32u],source%32u,
            (m->input_levels[source/32u]&(1u<<(source%32u)))!=0u ||
            s5l8920_cdma_nand_irq(m->cdma,channel));
    }
    for (unsigned bank=0;bank<S5L8920_SPI_COUNT;bank++) {
        unsigned source=S5L8920_SPI0_IRQ-bank;
        (void)pl192_set_line(&m->vic[0],source,
            (m->input_levels[0]&(1u<<source))!=0u || s5l8920_spi_irq(&m->spi[bank]));
    }
    (void)pl192_set_line(&m->vic[S5L8920_GPIO_IRQ/32u],S5L8920_GPIO_IRQ%32u,
                        (m->input_levels[S5L8920_GPIO_IRQ/32u]&(1u<<(S5L8920_GPIO_IRQ%32u)))!=0u ||
                        m->gpio_irq);
    for (unsigned bank=0;bank<S5L8920_UART_COUNT;bank++) {
        unsigned source=S5L8920_UART0_IRQ-bank;
        (void)pl192_set_line(&m->vic[0],source,
                            (m->input_levels[0]&(1u<<source))!=0u ||
                            s5l8920_uart_irq(uart_bank(m,bank)));
    }
    (void)pl192_set_line(&m->vic[0],S5L8920_DEADLINE_IRQ,
                        (m->input_levels[0]&(1u<<S5L8920_DEADLINE_IRQ))!=0u ||
                        m->deadline.pending);
    pl192_set_daisy(&m->vic[S5L8920_VIC_COUNT - 1u],false,false,0u);
    for (unsigned bank = S5L8920_VIC_COUNT - 1u; bank > 0u; bank--)
        pl192_set_daisy(&m->vic[bank - 1u],pl192_irq(&m->vic[bank]),
                       pl192_fiq(&m->vic[bank]),pl192_vector(&m->vic[bank]));
    m->cpu.irq_line = pl192_irq(&m->vic[0]);
    m->cpu.fiq_line = pl192_fiq(&m->vic[0]);
}

static void refresh_i2c_interrupt(s5l8920_t *m,unsigned bus) {
    unsigned source=S5L8920_I2C0_IRQ-bus;
    (void)pl192_set_line(&m->vic[0],source,
        (m->input_levels[0]&(1u<<source))!=0u ||
        (m->i2c[bus].control!=0u && m->i2c[bus].status!=0u));
    refresh_interrupts(m);
}

static bool gpio_control_supported(unsigned index,uint32_t control) {
    /* Preserve drive and peripheral fields without synthesizing pad signals.
     * The restore initializer writes input-disabled/off pins, and the kernel
     * output setter preserves input enable. Neither establishes DATA readback. */
    if ((control&~0xfffu) || (control&0x180u)==0x180u) return false;
    unsigned mode=control&0xeu;
    /* The kernel's peripheral selectors change only bits5/6, preserving
     * passive input/output/off modes and input enable. Their DATA source is
     * an explicit pad sample, never the ordinary GPIO output latch. */
    if (control&0x60u)
        return (control&0x10u) && (mode==0u || mode==2u || mode==0xeu);
    if (mode==2u || mode==0xeu) return (control&0x70u)==0x10u;
    if (!(control&0x200u)) return false;
    if (mode<=2u) return (control&0x10u)!=0u;
    return index<S5L8920_GPIO_IRQ_PINS && mode<=0xcu;
}

static void gpio_latch_level(s5l8920_t *m,unsigned index) {
    if (index>=S5L8920_GPIO_IRQ_PINS) return;
    const s5l8920_gpio_pin_t *pin=&m->gpio[index];
    unsigned mode=pin->control&0xeu;
    if (pin->programmed && pin->input_valid &&
        ((mode==4u && pin->input_high) || (mode==6u && !pin->input_high)))
        m->gpio_pending[index/32u]|=1u<<(index%32u);
}

static bool gpio_flash_select(s5l8920_t *m,unsigned index,uint32_t control) {
    for (unsigned bank=0;bank<S5L8920_SPI_COUNT;++bank) {
        sst25vf080b_t *flash=m->spi_flash[bank];
        if (!flash || m->spi_flash_cs[bank]!=index) continue;
        bool high=(control&1u)!=0u;
        if ((control&0x7eu)!=0x12u ||
            (m->spi[bank].busy && high!=((m->gpio[index].control&1u)!=0u))) return false;
        /* Attach forbids shared CS pins. Chip CE commit can refuse undefined
         * programming; in that case neither GPIO nor chip state is published. */
        return sst25vf080b_pins(flash,high,flash->wp_high,flash->hold_high);
    }
    return true;
}

static void gpio_refresh_irq(s5l8920_t *m) {
    m->gpio_irq=false;
    for (unsigned index=0;index<S5L8920_GPIO_IRQ_PINS;index++) {
        const s5l8920_gpio_pin_t *pin=&m->gpio[index];
        unsigned mode=pin->control&0xeu;
        if ((m->gpio_pending[index/32u]&(1u<<(index%32u))) && pin->programmed &&
            !(pin->control&0x10u) && mode>=4u && mode<=0xcu) {
            m->gpio_irq=true;
            break;
        }
    }
    refresh_interrupts(m);
}

static bool access_failed(void *ctx) {
    return ((const s5l8920_t *)ctx)->bus_failure.reason != S5L8920_BUS_OK;
}

static void fail(s5l8920_t *m, s5l8920_bus_reason_t reason, uint32_t address,
                 unsigned size, bool write, uint32_t value) {
    if (!access_failed(m))
        m->bus_failure = (s5l8920_bus_failure_t){reason,address,m->cpu.r[15],value,size,write};
}

static bool decode_vic(uint32_t address, unsigned *bank, uint32_t *offset) {
    if (address < S5L8920_VIC_BASE) return false;
    uint32_t relative = address - S5L8920_VIC_BASE;
    *bank = relative / S5L8920_VIC_STRIDE;
    *offset = relative % S5L8920_VIC_STRIDE;
    return *bank < S5L8920_VIC_COUNT && *offset < 0x1000u;
}

static bool vic_access_supported(const pl192_t *v, uint32_t offset) {
    /* The bus has no privilege sideband for LDRT/STRT or page-table walks.
     * Do not infer it from CPSR. Leave protection programming unavailable;
     * with protection clear, the other implemented selectors are accessible
     * to both privilege levels. The board's PL192 revision is also unverified. */
    return offset != PL192_PROTECTION && !v->protection && offset < 0xfe0u;
}

static bool decode_i2c(uint32_t address,unsigned *bus,uint32_t *offset) {
    if (address<S5L8920_I2C_BASE) return false;
    uint32_t relative=address-S5L8920_I2C_BASE;
    *bus=relative/S5L8920_I2C_STRIDE; *offset=relative%S5L8920_I2C_STRIDE;
    return *bus<S5L8920_I2C_COUNT && *offset<0x1000u;
}

static bool i2c_read(s5l8920_i2c_t *i,uint32_t offset,uint32_t *value) {
    if (offset==0xcu) { *value=i->status; return true; }
    if (offset==0x20u && i->rx_cursor<i->rx_count) {
        *value=i->rx[i->rx_cursor++]; return true;
    }
    return false;
}

static bool i2c_write(s5l8920_i2c_t *i,uint32_t offset,uint32_t value) {
    if (value>255u) return false;
    if (offset==0xcu) {
        if (value&~0x37u) return false;
        i->status&=(uint8_t)~value;
        return true;
    }
    if (i->active) return false;
    if (offset==8u) {
        if (value!=0u && value!=0x30u && value!=0xf0u) return false;
        i->control=(uint8_t)value; i->programmed|=16u;
        return true;
    }
    if (i->status || i->rx_cursor<i->rx_count) return false;
    switch (offset) {
    case 0u:
        if (value>0x7fu) return false;
        i->address=(uint8_t)value; i->programmed|=1u; return true;
    case 0x10u:
        i->subaddress=(uint8_t)value; i->programmed|=2u; return true;
    case 0x14u:
        if (value) return false;
        i->programmed|=4u; return true;
    case 0x18u:
        if (value>S5L8920_I2C_CAPACITY || value<i->tx_count) return false;
        i->length=(uint8_t)value; i->programmed|=8u; return true;
    case 0x20u:
        if (!(i->programmed&8u) || i->tx_count>=i->length) return false;
        i->tx[i->tx_count++]=(uint8_t)value; return true;
    case 0x24u:
        if ((value!=4u && value!=5u) || i->programmed!=31u || !i->control ||
            i->sequence==UINT64_MAX ||
            (value==4u ? (!i->length || i->tx_count!=0u) : i->tx_count!=i->length)) return false;
        i->write=value==5u; i->active=true; i->sequence++;
        i->rx_count=0u; i->rx_cursor=0u;
        return true;
    default: return false;
    }
}

static uint32_t read_value(s5l8920_t *m, uint32_t address, unsigned size) {
    if (access_failed(m)) return 0u;
    uint32_t ram_at;
    if (ram_offset(m,address,size,&ram_at)) {
        const uint8_t *p = m->ram + ram_at;
        uint32_t value = 0u;
        for (unsigned n = 0; n < size; n++) value |= (uint32_t)p[n] << (8u * n);
        return value;
    }
    if(sdhc_address(address)) {
        uint32_t value,offset=address-S5L8920_SDHC_BASE;
        if(!m->sdhc)fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if((address&(size-1u)) || offset>S5L8920_SDHC_SIZE-size)
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if(!sdhc_enabled(m) || endpoint_servicing(m) ||
                !s5l8920_sdhc_read(m->sdhc,offset,size,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    unsigned fmi_bank;uint32_t fmi_offset;
    if(fmi_address(address,&fmi_bank,&fmi_offset)) {
        uint32_t value;
        if(!m->fmi[fmi_bank] || !fmi_register_window(fmi_offset))
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if(!fmi_enabled(m,fmi_bank) || ((fmi_offset==0u || fmi_offset==0x808u || fmi_offset==0x80cu || fmi_offset==0x810u) && endpoint_servicing(m)) ||
                !s5l8920_fmi_read(m->fmi[fmi_bank],fmi_offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    if(iop_address(address)) {
        uint32_t offset=address-S5L8920_IOP_BASE,value;
        if(!m->iop || offset<0x100u || offset>=0x11cu)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if(!iop_enabled(m) || !s5l8920_iop_read(m->iop,offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    if(iop_vic_address(address)) {
        uint32_t value;
        if(!m->iop || !m->iop->vic_configured)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if(!iop_enabled(m) || !s5l8920_iop_vic_read(m->iop,address-S5L8920_IOP_VIC_BASE,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    bool aes;uint32_t cdma_offset;
    if(cdma_address(address,&aes,&cdma_offset)) {
        uint32_t value;
        if(!m->cdma || (aes?cdma_offset>=0x40u:(cdma_offset%0x1000u)>=0x18u))
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if(!cdma_enabled(m) || !s5l8920_cdma_read(m->cdma,aes,cdma_offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    if (dsim_address(address)) {
        uint32_t offset=address-S5L8920_DSIM_BASE,value;
        if (!m->dsim || offset>=0x80u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!dsim_enabled(m) || !s5l8920_dsim_read(m->dsim,offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    if (swi_address(address)) {
        uint32_t value,offset=address-S5L8920_SWI_BASE;
        if (!m->swi || offset>=0x28u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!swi_enabled(m) || !s5l8920_swi_read(m->swi,offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    unsigned spi_bank; uint32_t spi_offset;
    if (spi_address(address,&spi_bank,&spi_offset)) {
        uint32_t value;
        if (spi_offset>=0x50u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!s5l8920_spi_read(&m->spi[spi_bank],spi_offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else { refresh_interrupts(m); return value; }
        return 0u;
    }
    unsigned dart_bank; uint32_t dart_offset;
    if (dart_address(address,&dart_bank,&dart_offset)) {
        uint32_t value;
        if (dart_offset>=24u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!s5l8920_dart_read(&m->dart[dart_bank],dart_offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    if (dmc_address(address)) {
        uint32_t offset=address-S5L8920_DMC_BASE;
        int index=dmc_index(offset&~3u);
        if (index<0 && offset>=12u) {
            fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
            return 0u;
        }
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (index<0 || !dmc_config_access(&m->dmc) ||
                 !(m->dmc.programmed&(UINT64_C(1)<<(unsigned)index)))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return m->dmc.value[index];
        return 0u;
    }
    if (aes_key_disable_address(address)) {
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!aes_key_disable_enabled(m))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return m->aes_key_disable.value;
        return 0u;
    }
    if (audio_route_address(m,address)) {
        fail(m,size==4u && !(address&3u) ? S5L8920_BUS_REGISTER_REFUSED :
             S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        return 0u;
    }
    if (audio_nco_address(address)) {
        unsigned index=(address-S5L8920_AUDIO_NCO_BASE)/4u;
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!audio_gate_open(m) || !index || !(m->audio_nco.programmed&(1u<<index)))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return m->audio_nco.coefficient[index-1u];
        return 0u;
    }
    if (usb_address(address)) {
        int index=usb_control_index(address);
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (index<0 || !m->usb_control[index].configured)
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return m->usb_control[index].value;
        return 0u;
    }
    unsigned bank; uint32_t offset, value;
    if (decode_i2c(address,&bank,&offset)) {
        if ((size!=1u && size!=4u) || (offset&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!i2c_read(&m->i2c[bank],offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return value;
        return 0u;
    }
    if (address>=S5L8920_GPIO_BASE && address-S5L8920_GPIO_BASE<0x1000u) {
        offset=address-S5L8920_GPIO_BASE;
        if (size!=4u || (offset&3u)) {
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        } else if (offset/4u<S5L8920_GPIO_PIN_COUNT) {
            const s5l8920_gpio_pin_t *pin=&m->gpio[offset/4u];
            bool output=(pin->control&0x6eu)==2u;
            if (pin->programmed && (pin->control&0x200u) && (output || pin->input_valid))
                return output ? pin->control :
                       (pin->control&~1u)|(pin->input_high ? 1u:0u);
            if (pin->programmed && !(pin->control&0x200u) && pin->inactive_valid)
                return (pin->control&~1u)|(pin->inactive_high ? 1u:0u);
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        } else if (offset>=S5L8920_GPIO_IRQ_STATUS &&
                   offset-S5L8920_GPIO_IRQ_STATUS<4u*S5L8920_GPIO_IRQ_GROUPS)
            return m->gpio_pending[(offset-S5L8920_GPIO_IRQ_STATUS)/4u];
        else fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        return 0u;
    }
    if (address>=S5L8920_CHIPID_BASE && address-S5L8920_CHIPID_BASE<16u) {
        offset=address-S5L8920_CHIPID_BASE;
        if (size!=4u || (offset&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!(m->chipid_configured&(1u<<(offset/4u))))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else return m->chipid_words[offset/4u];
        return 0u;
    }
    if (address>=S5L8920_PMGR_BASE && address-S5L8920_PMGR_BASE<0x2000u) {
        offset=address-S5L8920_PMGR_BASE;
        if (size!=4u || (offset&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (offset==S5L8920_TIMEBASE_LOW) return (uint32_t)m->timebase_ticks;
        else if (offset==S5L8920_TIMEBASE_HIGH) return (uint32_t)(m->timebase_ticks>>32);
        else if (offset==S5L8920_DEADLINE_COUNT && m->deadline.programmed && !m->deadline.expired)
            return m->deadline.remaining;
        else if (address==S5L8920_POWERID && m->powerid.configured) return m->powerid.value;
        else if (address==S5L8920_MIU_CONTROL && m->miu.configured) return m->miu.value;
        else if (address>=S5L8920_PLL_BASE &&
                 address-S5L8920_PLL_BASE<4u*S5L8920_PLL_COUNT &&
                 m->pll[(address-S5L8920_PLL_BASE)/4u].configured) {
            const s5l8920_pll_t *pll=&m->pll[(address-S5L8920_PLL_BASE)/4u];
            bool ready=(pll->value&1u) && pll->reference_hz && !pll->remaining;
            return pll->value|(ready ? 0x20000u : 0u);
        } else if (address>=S5L8920_CLOCK_SELECT_BASE &&
                 address-S5L8920_CLOCK_SELECT_BASE<4u*S5L8920_CLOCK_SELECT_COUNT &&
                 m->clock_selector[(address-S5L8920_CLOCK_SELECT_BASE)/4u].programmed)
            return m->clock_selector[(address-S5L8920_CLOCK_SELECT_BASE)/4u].value;
        else if (address>=S5L8920_CLOCK_GATE_BASE &&
                 address-S5L8920_CLOCK_GATE_BASE<4u*S5L8920_CLOCK_GATE_COUNT &&
                 m->clock_gate[(address-S5L8920_CLOCK_GATE_BASE)/4u].configured)
            return m->clock_gate[(address-S5L8920_CLOCK_GATE_BASE)/4u].value;
        else fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        return 0u;
    }
    if (decode_uart(address,&bank,&offset)) {
        if (size!=4u || (offset&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
        else if (!s5l8920_uart_read(uart_bank(m,bank),offset,&value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
        else { refresh_interrupts(m); return value; }
        return 0u;
    }
    if (!decode_vic(address,&bank,&offset)) {
        fail(m,S5L8920_BUS_UNMAPPED,address,size,false,0u);
    } else if (size != 4u || (offset & 3u)) {
        fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,false,0u);
    } else if (!vic_access_supported(&m->vic[bank],offset) ||
               !pl192_read(&m->vic[bank],offset,true,&value)) {
        fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,false,0u);
    } else {
        refresh_interrupts(m);
        return value;
    }
    return 0u; /* The checked-bus contract prevents the CPU consuming this. */
}

static void write_value(s5l8920_t *m, uint32_t address, unsigned size, uint32_t value) {
    if (access_failed(m)) return;
    uint32_t ram_at;
    if (ram_offset(m,address,size,&ram_at)) {
        uint8_t *p = m->ram + ram_at;
        for (unsigned n = 0; n < size; n++) p[n] = (uint8_t)(value >> (8u * n));
        return;
    }
    if(sdhc_address(address)) {
        uint32_t offset=address-S5L8920_SDHC_BASE;
        if(!m->sdhc)fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if((address&(size-1u)) || offset>S5L8920_SDHC_SIZE-size)
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if(!sdhc_enabled(m) || endpoint_servicing(m) ||
                !s5l8920_sdhc_write(m->sdhc,offset,size,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    unsigned fmi_bank;uint32_t fmi_offset;
    if(fmi_address(address,&fmi_bank,&fmi_offset)) {
        if(!m->fmi[fmi_bank] || !fmi_register_window(fmi_offset))
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if(!fmi_enabled(m,fmi_bank) || ((fmi_offset==0u || fmi_offset==0x808u || fmi_offset==0x80cu || fmi_offset==0x810u) && endpoint_servicing(m)) ||
                !s5l8920_fmi_write(m->fmi[fmi_bank],fmi_offset,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else refresh_iop_fmi_interrupts(m);
        return;
    }
    if(iop_address(address)) {
        uint32_t offset=address-S5L8920_IOP_BASE;
        if(!m->iop || offset<0x100u || offset>=0x11cu)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if(!iop_enabled(m) || !s5l8920_iop_write(m->iop,offset,value,iop_ram,m))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    if(iop_vic_address(address)) {
        if(!m->iop || !m->iop->vic_configured)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if(!iop_enabled(m) || !s5l8920_iop_vic_write(m->iop,address-S5L8920_IOP_VIC_BASE,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    bool aes;uint32_t cdma_offset;
    if(cdma_address(address,&aes,&cdma_offset)) {
        if(!m->cdma || (aes?cdma_offset>=0x40u:(cdma_offset%0x1000u)>=0x18u))
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if(size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if(!cdma_enabled(m) || !s5l8920_cdma_write(m->cdma,aes,cdma_offset,value,cdma_ram,m))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else refresh_interrupts(m);
        return;
    }
    if (dsim_address(address)) {
        uint32_t offset=address-S5L8920_DSIM_BASE;
        if (!m->dsim || offset>=0x80u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!dsim_enabled(m) || !s5l8920_dsim_write(m->dsim,offset,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    if (swi_address(address)) {
        uint32_t offset=address-S5L8920_SWI_BASE;
        if (!m->swi || offset>=0x28u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!swi_enabled(m) || !s5l8920_swi_write(m->swi,offset,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    unsigned spi_bank; uint32_t spi_offset;
    if (spi_address(address,&spi_bank,&spi_offset)) {
        if (spi_offset>=0x50u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!s5l8920_spi_write(&m->spi[spi_bank],spi_offset,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else refresh_interrupts(m);
        return;
    }
    unsigned dart_bank; uint32_t dart_offset;
    if (dart_address(address,&dart_bank,&dart_offset)) {
        if (dart_offset>=24u)
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
        else if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!s5l8920_dart_write(&m->dart[dart_bank],dart_offset,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    if (dmc_address(address)) {
        uint32_t offset=address-S5L8920_DMC_BASE;
        int index=dmc_index(offset&~3u);
        if (index<0 && offset>=12u) {
            fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
            return;
        }
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (index<0 || !dmc_config_access(&m->dmc) ||
                 !dmc_config_value((unsigned)index,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else {
            /* LPDDR forces the CAS half-cycle bit to zero (DDI0331E3.3.6). */
            m->dmc.value[index]=index==2 ? value&~1u : value;
            m->dmc.programmed|=UINT64_C(1)<<(unsigned)index;
        }
        return;
    }
    if (aes_key_disable_address(address)) {
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!aes_key_disable_enabled(m) || value>UINT16_MAX)
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else m->aes_key_disable.value|=(uint16_t)value;
        return;
    }
    if (audio_route_address(m,address)) {
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!audio_gate_open(m) || !audio_route_write(&m->audio_routing,address,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    if (audio_nco_address(address)) {
        unsigned index=(address-S5L8920_AUDIO_NCO_BASE)/4u;
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!audio_gate_open(m) || (!index && value!=0u && value!=0xd00u))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else {
            if (!index) m->audio_nco.control=value;
            else m->audio_nco.coefficient[index-1u]=value;
            m->audio_nco.programmed|=(uint8_t)(1u<<index);
        }
        return;
    }
    if (usb_address(address)) {
        static const uint32_t masks[S5L8920_USB_CONTROL_COUNT]={3u,0x1fu,3u,1u,6u,0xe3fu};
        int index=usb_control_index(address);
        if (size!=4u || (address&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (index<0 || !m->usb_control[index].configured ||
                 ((value^m->usb_control[index].value)&~masks[index]) ||
                 (index==5 && value!=m->usb_control[index].value && (value&0xe3fu)!=0xe3fu))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else m->usb_control[index].value=value;
        return;
    }
    unsigned bank; uint32_t offset;
    if (decode_i2c(address,&bank,&offset)) {
        if ((size!=1u && size!=4u) || (offset&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!i2c_write(&m->i2c[bank],offset,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else refresh_i2c_interrupt(m,bank);
        return;
    }
    if (address>=S5L8920_GPIO_BASE && address-S5L8920_GPIO_BASE<0x1000u) {
        offset=address-S5L8920_GPIO_BASE;
        if (size!=4u || (offset&3u)) {
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        } else if (offset/4u<S5L8920_GPIO_PIN_COUNT && gpio_control_supported(offset/4u,value)) {
            if (m->pinot && offset/4u==S5L8920_PINOT_RESET_PIN && (value&0x7eu)!=0x12u) {
                fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);return;
            }
            if (!gpio_flash_select(m,offset/4u,value)) {
                fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
                return;
            }
            s5l8920_gpio_pin_t *pin=&m->gpio[offset/4u];
            pin->control=(uint16_t)value;
            pin->programmed=true;
            pin->inactive_valid=pin->inactive_high=false;
            if (m->pinot && offset/4u==S5L8920_PINOT_RESET_PIN)
                (void)pinot_panel_reset_pin(m->pinot,(value&1u)!=0u);
            gpio_latch_level(m,offset/4u);
            gpio_refresh_irq(m);
        } else if (offset>=S5L8920_GPIO_IRQ_STATUS &&
                   offset-S5L8920_GPIO_IRQ_STATUS<4u*S5L8920_GPIO_IRQ_GROUPS) {
            unsigned group=(offset-S5L8920_GPIO_IRQ_STATUS)/4u;
            m->gpio_pending[group]&=~value;
            for (unsigned index=32u*group;index<32u*(group+1u);index++) gpio_latch_level(m,index);
            gpio_refresh_irq(m);
        } else fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    if (address>=S5L8920_CHIPID_BASE && address-S5L8920_CHIPID_BASE<16u) {
        fail(m,(size!=4u || (address&3u)) ? S5L8920_BUS_ACCESS_UNIMPLEMENTED :
             S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    if (address>=S5L8920_PMGR_BASE && address-S5L8920_PMGR_BASE<0x2000u) {
        offset=address-S5L8920_PMGR_BASE;
        if (size!=4u || (offset&3u)) {
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        } else if (address==S5L8920_MIU_CONTROL) {
            unsigned selection=value&3u;
            if (m->miu.configured && !((value^m->miu.value)&~3u) &&
                (selection==1u || selection==2u)) {
                m->miu.value=value;
                ram_boot_window(m,selection==2u);
            } else fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        } else if (address==S5L8920_POWERID) {
            if (m->powerid.configured && !((value^m->powerid.value)&0xfcu)) m->powerid.value=value;
            else fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        } else if (address>=S5L8920_PLL_BASE &&
                   address-S5L8920_PLL_BASE<4u*S5L8920_PLL_COUNT) {
            s5l8920_pll_t *pll=&m->pll[(address-S5L8920_PLL_BASE)/4u];
            uint32_t control=value&~0x20000u;
            bool valid=!(control&~0x43f0ff0fu) && (!(control&1u) ||
                ((control&0x40000000u) && (control&0xff00u) && (control&0x3f00000u)));
            if (!pll->configured || !valid)
                fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
            else {
                pll->value=control;
                pll->remaining=(control&1u) ? pll->settling_cycles : 0u;
            }
        } else if (address>=S5L8920_CLOCK_SELECT_BASE &&
                   address-S5L8920_CLOCK_SELECT_BASE<4u*S5L8920_CLOCK_SELECT_COUNT) {
            unsigned index=(address-S5L8920_CLOCK_SELECT_BASE)/4u;
            uint32_t mask=index==15u ? 0xfffffu : (index==10u ? 0xff0fffu : 0xfffu);
            if (value&~mask) fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
            else {
                m->clock_selector[index].value=value;
                m->clock_selector[index].programmed=true;
            }
        } else if (address>=S5L8920_CLOCK_GATE_BASE &&
                   address-S5L8920_CLOCK_GATE_BASE<4u*S5L8920_CLOCK_GATE_COUNT) {
            unsigned index=(address-S5L8920_CLOCK_GATE_BASE)/4u;
            if(!clock_gate_write(m,index,value))
                fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        } else if (offset==S5L8920_DEADLINE_COUNT) {
            m->deadline.remaining=value;
            m->deadline.programmed=true;
            m->deadline.expired=false;
        } else if (offset==S5L8920_DEADLINE_CONTROL && !(value&~3u) &&
                   (!(value&1u) || m->deadline.programmed)) {
            m->deadline.enabled=(value&1u)!=0u;
            if (value&2u) m->deadline.pending=false;
            refresh_interrupts(m);
        } else fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        return;
    }
    if (decode_uart(address,&bank,&offset)) {
        if (size!=4u || (offset&3u))
            fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
        else if (!s5l8920_uart_write(uart_bank(m,bank),offset,value))
            fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
        else refresh_interrupts(m);
        return;
    }
    if (!decode_vic(address,&bank,&offset)) {
        fail(m,S5L8920_BUS_UNMAPPED,address,size,true,value);
    } else if (size != 4u || (offset & 3u)) {
        fail(m,S5L8920_BUS_ACCESS_UNIMPLEMENTED,address,size,true,value);
    } else if (!vic_access_supported(&m->vic[bank],offset) ||
               !pl192_write(&m->vic[bank],offset,true,value)) {
        fail(m,S5L8920_BUS_REGISTER_REFUSED,address,size,true,value);
    } else refresh_interrupts(m);
}

#define ACCESSORS(bits) \
static uint##bits##_t read##bits(void *ctx, uint32_t address) { \
    return (uint##bits##_t)read_value(ctx,address,(bits)/8u); \
} \
static void write##bits(void *ctx, uint32_t address, uint##bits##_t value) { \
    write_value(ctx,address,(bits)/8u,value); \
}
ACCESSORS(8)
ACCESSORS(16)
ACCESSORS(32)

static uint8_t *host_ram(void *ctx, uint32_t address, uint32_t size) {
    s5l8920_t *m = ctx;
    uint32_t offset;
    return size && ram_offset(m,address,size,&offset) ? m->ram + offset : NULL;
}

bool s5l8920_load(s5l8920_t *m, uint32_t address, const void *data, size_t size) {
    uint32_t offset;
    if ((!data && size) || !ram_offset(m,address,size,&offset)) return false;
    if (size) memmove(m->ram + offset,data,size);
    return true;
}

bool s5l8920_set_ram_boot_window(s5l8920_t *m, bool enabled) {
    if (!m || !m->ram) return false;
    if (m->miu.configured && enabled!=((m->miu.value&3u)==2u)) return false;
    ram_boot_window(m,enabled);
    return true;
}

void s5l8920_clear_bus_failure(s5l8920_t *m) {
    if (m) memset(&m->bus_failure,0,sizeof m->bus_failure);
}

static void nvram_header(uint8_t *p, uint8_t signature, uint16_t blocks,
                         const char *name, size_t name_size) {
    p[0]=signature;
    p[2]=(uint8_t)blocks; p[3]=(uint8_t)(blocks>>8);
    memcpy(p+4,name,name_size);
    unsigned sum=p[0];
    for (unsigned n=2u;n<16u;n++) sum+=p[n];
    while (sum>255u) sum=(sum&255u)+(sum>>8);
    p[1]=(uint8_t)sum;
}

bool s5l8920_build_empty_nvram_proxy(void *data, size_t size) {
    if (!data || size!=S5L8920_NVRAM_PROXY_SIZE) return false;
    uint8_t *p=data;
    memset(p,0,size);
    /* Original serializer: 32-byte bank header, 16-byte common header with
     * 0x7f0 variable bytes, then a free partition covering the remainder.
     * The proxy starts zeroed; an empty variable list leaves its payload zero. */
    nvram_header(p,0x5au,2u,"nvram",6u);
    p[0x14u]=1u;
    nvram_header(p+0x20u,0x70u,0x80u,"common",7u);
    nvram_header(p+0x820u,0x7fu,0x17eu,"wwwwwwwwwwww",12u);
    uint32_t sum=lzss_adler32(p+0x14u,size-0x14u);
    for (unsigned n=0;n<4u;n++) p[0x10u+n]=(uint8_t)(sum>>(8u*n));
    return true;
}

bool s5l8920_uart0_clock(s5l8920_t *m,bool nclk,uint64_t ticks,
                        uint8_t *output,size_t capacity,size_t *count) {
    return s5l8920_uart_bank_clock(m,0u,nclk,ticks,output,capacity,count);
}

bool s5l8920_spi_bank_configure_link(s5l8920_t *m,unsigned bank,unsigned tx_low,unsigned rx_high) {
    if (!m || !m->ram || bank>=S5L8920_SPI_COUNT ||
        !s5l8920_spi_configure_link(&m->spi[bank],tx_low,rx_high)) return false;
    refresh_interrupts(m);return true;
}
bool s5l8920_spi_bank_serial_clock(s5l8920_t *m,unsigned bank,uint64_t cycles,
    const uint32_t *received,size_t received_count,uint32_t *transmitted,size_t capacity,size_t *count) {
    if (!m || !m->ram || bank>=S5L8920_SPI_COUNT || m->spi_flash[bank] ||
        !s5l8920_spi_serial_clock(&m->spi[bank],cycles,received,received_count,transmitted,capacity,count)) return false;
    refresh_interrupts(m);return true;
}
bool s5l8920_spi_bank_delay_clock(s5l8920_t *m,unsigned bank,uint64_t cycles) {
    if (!m || !m->ram || bank>=S5L8920_SPI_COUNT || !s5l8920_spi_delay_clock(&m->spi[bank],cycles)) return false;
    refresh_interrupts(m);return true;
}

bool s5l8920_spi_attach_flash(s5l8920_t *m,unsigned bank,sst25vf080b_t *flash,
    unsigned cs_pin,unsigned gate,unsigned tx_low,unsigned rx_high,uint8_t bias_value,uint8_t bias_known) {
    if (!m || !m->ram || bank>=S5L8920_SPI_COUNT || !flash ||
        !flash->initialized || cs_pin>=S5L8920_GPIO_PIN_COUNT ||
        gate>=S5L8920_CLOCK_GATE_COUNT || (m->pinot && cs_pin==S5L8920_PINOT_RESET_PIN)) return false;
    if (m->spi_flash[bank])
        return m->spi_flash[bank]==flash && m->spi_flash_cs[bank]==cs_pin &&
            m->spi_flash_gate[bank]==gate && m->spi_flash_bias[bank]==bias_value &&
            m->spi_flash_bias_known[bank]==bias_known && m->spi[bank].tx_low==tx_low &&
            m->spi[bank].rx_high==rx_high;
    const s5l8920_gpio_pin_t *pin=&m->gpio[cs_pin];
    if (!pin->programmed || (pin->control&0x7eu)!=0x12u ||
        !m->clock_gate[gate].configured || m->spi[bank].control_programmed) return false;
    for (unsigned i=0;i<S5L8920_SPI_COUNT;++i)
        if (m->spi_flash[i] && (m->spi_flash[i]==flash || m->spi_flash_cs[i]==cs_pin)) return false;
    s5l8920_spi_t next=m->spi[bank];
    sst25vf080b_t peer=*flash;
    if (!s5l8920_spi_configure_link(&next,tx_low,rx_high) ||
        !sst25vf080b_pins(&peer,(pin->control&1u)!=0u,peer.wp_high,peer.hold_high)) return false;
    m->spi[bank]=next;*flash=peer;
    m->spi_flash[bank]=flash;m->spi_flash_cs[bank]=cs_pin;m->spi_flash_gate[bank]=gate;
    m->spi_flash_bias[bank]=bias_value;m->spi_flash_bias_known[bank]=bias_known;
    refresh_interrupts(m);return true;
}
bool s5l8920_spi_bank_flash_clock(s5l8920_t *m,unsigned bank,bool nclk,uint64_t cycles,size_t *count) {
    if (!m || !m->ram || bank>=S5L8920_SPI_COUNT || !count || !m->spi_flash[bank]) return false;
    const s5l8920_clock_gate_t *gate=&m->clock_gate[m->spi_flash_gate[bank]];
    if (!gate->configured) return false;
    unsigned enabled=gate->value&15u;
    if (!enabled) { *count=0u;return true; }
    if (enabled!=15u || !s5l8920_spi_flash_source_clock(&m->spi[bank],m->spi_flash[bank],
        nclk,cycles,m->spi_flash_bias[bank],m->spi_flash_bias_known[bank],count)) return false;
    refresh_interrupts(m);return true;
}

bool s5l8920_uart_bank_clock(s5l8920_t *m,unsigned bank,bool nclk,uint64_t ticks,
                            uint8_t *output,size_t capacity,size_t *count) {
    if (!m || !m->ram || bank>=S5L8920_UART_COUNT ||
        !s5l8920_uart_clock(uart_bank(m,bank),nclk,ticks,output,capacity,count)) return false;
    refresh_interrupts(m);
    return true;
}

bool s5l8920_uart0_receive(s5l8920_t *m,uint8_t byte) {
    return s5l8920_uart_bank_receive(m,0u,byte);
}

bool s5l8920_uart_bank_receive(s5l8920_t *m,unsigned bank,uint8_t byte) {
    if (!m || !m->ram || bank>=S5L8920_UART_COUNT || !s5l8920_uart_receive(uart_bank(m,bank),byte)) return false;
    refresh_interrupts(m);
    return true;
}

bool s5l8920_uart_bank_cts(s5l8920_t *m,unsigned bank,bool asserted) {
    if (!m || !m->ram || bank>=S5L8920_UART_COUNT || !s5l8920_uart_cts(uart_bank(m,bank),asserted)) return false;
    refresh_interrupts(m);
    return true;
}

bool s5l8920_uart_bank_receive_timeout(s5l8920_t *m,unsigned bank) {
    if (!m || !m->ram || bank>=S5L8920_UART_COUNT || !s5l8920_uart_receive_timeout(uart_bank(m,bank))) return false;
    refresh_interrupts(m);
    return true;
}

bool s5l8920_uart_divisor_configure(s5l8920_t *m,unsigned bank,uint32_t initial) {
    if (!m || !m->ram || bank>=S5L8920_UART_COUNT || (initial&~0xfffffu) || ((initial>>16)&15u)>8u) return false;
    if (m->uart_divisor_configured[bank]) return m->uart_divisor_initial[bank]==initial;
    s5l8920_uart_t *u=uart_bank(m,bank);
    if (u->programmed&16u) return false;
    u->ubrdiv=initial;u->programmed|=16u;
    m->uart_divisor_initial[bank]=initial;m->uart_divisor_configured[bank]=true;
    return true;
}

bool s5l8920_gpio_input(s5l8920_t *m,unsigned pin,bool high) {
    if (!m || !m->ram || pin>=S5L8920_GPIO_PIN_COUNT) return false;
    unsigned mode=m->gpio[pin].control&0xeu;
    if (pin<S5L8920_GPIO_IRQ_PINS && m->gpio[pin].programmed &&
        m->gpio[pin].input_valid && high!=m->gpio[pin].input_high &&
        ((mode==8u && high) || (mode==0xau && !high) || mode==0xcu))
        m->gpio_pending[pin/32u]|=1u<<(pin%32u);
    m->gpio[pin].input_high=high;
    m->gpio[pin].input_valid=true;
    m->gpio[pin].inactive_valid=m->gpio[pin].inactive_high=false;
    gpio_latch_level(m,pin);
    gpio_refresh_irq(m);
    return true;
}

bool s5l8920_gpio_inactive_readback(s5l8920_t *m,unsigned pin,bool high) {
    if (!m || !m->ram || pin>=S5L8920_GPIO_PIN_COUNT || !m->gpio[pin].programmed ||
        (m->gpio[pin].control&0x26eu)!=0xeu) return false;
    m->gpio[pin].inactive_high=high;
    m->gpio[pin].inactive_valid=true;
    return true;
}

bool s5l8920_timebase_clock(s5l8920_t *m,uint64_t ticks) {
    if (!m || !m->ram) return false;
    if(m->iop && m->iop->timer.configured &&
       !s5l8920_iop_timer_clock(m->iop,ticks))return false;
    m->timebase_ticks+=ticks;
    if (ticks && m->deadline.enabled && m->deadline.programmed && !m->deadline.expired) {
        if (ticks>=m->deadline.remaining) {
            m->deadline.remaining=0u;
            m->deadline.expired=true;
            m->deadline.pending=true;
        } else m->deadline.remaining-=(uint32_t)ticks;
    }
    refresh_interrupts(m);
    return true;
}

bool s5l8920_set_irq(s5l8920_t *m, unsigned source, bool asserted) {
    if (!m || !m->ram || source >= S5L8920_IRQ_COUNT) return false;
    unsigned bank = source / 32u, line = source % 32u;
    if (asserted) m->input_levels[bank] |= 1u << line;
    else m->input_levels[bank] &= ~(1u << line);
    (void)pl192_set_line(&m->vic[bank],line,asserted);
    if (source<=S5L8920_I2C0_IRQ && S5L8920_I2C0_IRQ-source<S5L8920_I2C_COUNT)
        refresh_i2c_interrupt(m,S5L8920_I2C0_IRQ-source);
    else refresh_interrupts(m);
    return true;
}

bool s5l8920_i2c_request(const s5l8920_t *m,unsigned bus,s5l8920_i2c_request_t *request) {
    if (!m || !m->ram || bus>=S5L8920_I2C_COUNT || !request || !m->i2c[bus].active) return false;
    const s5l8920_i2c_t *i=&m->i2c[bus];
    s5l8920_i2c_request_t result={0};
    result.sequence=i->sequence; result.address=i->address;
    result.subaddress=i->subaddress; result.length=i->length; result.write=i->write;
    if (i->write) memcpy(result.data,i->tx,i->length);
    *request=result;
    return true;
}

bool s5l8920_i2c_complete(s5l8920_t *m,unsigned bus,uint64_t sequence,
                         bool success,const uint8_t *data,size_t size) {
    if (!m || !m->ram || bus>=S5L8920_I2C_COUNT) return false;
    s5l8920_i2c_t *i=&m->i2c[bus];
    if (!i->active || sequence!=i->sequence) return false;
    if (success && !i->write) {
        if (!data || size!=i->length) return false;
    } else if (data || size) return false;
    if (size) memmove(i->rx,data,size);
    i->rx_count=(unsigned)size; i->rx_cursor=0u; i->tx_count=0u;
    i->active=false; i->status=success ? 0x10u:0x20u;
    refresh_i2c_interrupt(m,bus);
    return true;
}

bool s5l8920_lis331dl_service(s5l8920_t *m,unsigned bus,uint64_t sequence,
                            lis331dl_t *device) {
    s5l8920_i2c_request_t request;
    if(!device || !s5l8920_i2c_request(m,bus,&request) || request.sequence!=sequence)return false;
    lis331dl_t next=*device;
    uint8_t data[LIS331DL_MAX_TRANSFER];
    bool accepted=request.write?
        lis331dl_write(&next,request.address,request.subaddress,request.data,request.length):
        lis331dl_read(&next,request.address,request.subaddress,data,request.length);
    if(!accepted || !s5l8920_i2c_complete(m,bus,sequence,true,
        request.write?NULL:data,request.write?0u:request.length))return false;
    *device=next;return true;
}

bool s5l8920_ak8973_service(s5l8920_t *m,unsigned bus,uint64_t sequence,
                           ak8973_t *device) {
    s5l8920_i2c_request_t request;
    if(!device || !s5l8920_i2c_request(m,bus,&request) || request.sequence!=sequence)return false;
    ak8973_t next=*device;
    uint8_t data[AK8973_MAX_TRANSFER];
    bool accepted=request.write?
        ak8973_write(&next,request.address,request.subaddress,request.data,request.length):
        ak8973_read(&next,request.address,request.subaddress,data,request.length);
    if(!accepted || !s5l8920_i2c_complete(m,bus,sequence,true,
        request.write?NULL:data,request.write?0u:request.length))return false;
    *device=next;return true;
}

bool s5l8920_pmu_rtc_configure(s5l8920_t *m,uint32_t counter,uint32_t offset) {
    if (!m || !m->ram || m->i2c[0].active || m->i2c[0].status ||
        m->i2c[0].rx_cursor<m->i2c[0].rx_count) return false;
    m->pmu_rtc_counter=counter; m->pmu_rtc_offset=offset;
    m->pmu_rtc_configured=true;
    return true;
}

bool s5l8920_pmu_rtc_advance(s5l8920_t *m,uint32_t units) {
    if (!m || !m->ram || !m->pmu_rtc_configured) return false;
    m->pmu_rtc_counter+=units;
    return true;
}

bool s5l8920_pmu_rtc_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram || !m->pmu_rtc_configured) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    if (!i->active || i->sequence!=sequence || i->address!=0x74u || i->length!=4u ||
        (i->subaddress!=0x64u && (i->subaddress!=0x4cu || i->write))) return false;
    uint32_t value;
    if (i->write) {
        value=(uint32_t)i->tx[0]|((uint32_t)i->tx[1]<<8)|
              ((uint32_t)i->tx[2]<<16)|((uint32_t)i->tx[3]<<24);
        if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
        m->pmu_rtc_offset=value;
    } else {
        uint8_t response[4];
        value=i->subaddress==0x4cu ? m->pmu_rtc_counter:m->pmu_rtc_offset;
        for (unsigned n=0;n<4u;n++) response[n]=(uint8_t)(value>>(n*8u));
        if (!s5l8920_i2c_complete(m,0u,sequence,true,response,sizeof response)) return false;
    }
    return true;
}

bool s5l8920_pmu_control_configure(s5l8920_t *m,uint8_t initial) {
    if (!m || !m->ram) return false;
    if (m->pmu_control_configured) return m->pmu_control_initial==initial;
    if (m->i2c[0].active || m->i2c[0].status || m->i2c[0].rx_cursor<m->i2c[0].rx_count)
        return false;
    m->pmu_control_initial=m->pmu_control_value=initial;
    m->pmu_control_configured=true;
    return true;
}

bool s5l8920_pmu_control_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram || !m->pmu_control_configured) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    if (!i->active || i->sequence!=sequence || i->address!=0x74u ||
        i->subaddress!=S5L8920_PMU_CONTROL_REGISTER || i->length!=1u) return false;
    if (i->write) {
        uint8_t value=i->tx[0];
        if ((value^m->pmu_control_value)&~0x10u) return false;
        if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
        m->pmu_control_value=value;
        return true;
    }
    return s5l8920_i2c_complete(m,0u,sequence,true,&m->pmu_control_value,1u);
}

bool s5l8920_pmu_adc_request(const s5l8920_t *m,s5l8920_pmu_adc_request_t *request) {
    if (!m || !m->ram || !request || !m->pmu_adc.programmed || !(m->pmu_adc.control&0x10u))
        return false;
    s5l8920_pmu_adc_request_t result={0};
    result.sequence=m->pmu_adc.sequence;result.control=m->pmu_adc.control;
    *request=result;
    return true;
}

bool s5l8920_pmu_adc_complete(s5l8920_t *m,uint64_t sequence,uint8_t low,uint8_t high) {
    if (!m || !m->ram) return false;
    s5l8920_pmu_adc_t *a=&m->pmu_adc;
    if (!a->programmed || !(a->control&0x10u) || a->sequence!=sequence) return false;
    a->result[0]=low;a->result[1]=high;a->result_valid=true;
    a->control&=(uint8_t)~0x10u;
    if (m->pmu_events.configured) (void)s5l8920_pmu_events_raise(m,UINT32_C(0x2000));
    return true;
}

bool s5l8920_pmu_adc_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    s5l8920_pmu_adc_t *a=&m->pmu_adc;
    if (!i->active || i->sequence!=sequence || i->address!=0x74u) return false;
    if (i->subaddress==S5L8920_PMU_ADC_CONTROL && i->length==1u) {
        if (!i->write) return a->programmed &&
            s5l8920_i2c_complete(m,0u,sequence,true,&a->control,1u);
        uint8_t value=i->tx[0];
        bool start=(value&0x10u)!=0u;
        if ((value&0x40u) || (start && ((a->control&0x10u) || a->sequence==UINT64_MAX))) return false;
        if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
        a->control=value;a->programmed=true;a->result_valid=false;
        if (start) a->sequence++;
        return true;
    }
    if (i->subaddress==0x31u && i->length==2u && !i->write && a->result_valid)
        return s5l8920_i2c_complete(m,0u,sequence,true,a->result,2u);
    return false;
}

static void pmu_events_refresh(s5l8920_t *m) {
    const s5l8920_pmu_events_t *e=&m->pmu_events;
    if (e->configured && e->masks_programmed==15u)
        (void)s5l8920_gpio_input(m,S5L8920_PMU_IRQ_PIN,(e->pending&~e->masks)==0u);
}

bool s5l8920_pmu_events_configure(s5l8920_t *m,uint32_t initial) {
    if (!m || !m->ram) return false;
    s5l8920_pmu_events_t *e=&m->pmu_events;
    if (e->configured) return e->initial==initial;
    e->initial=e->pending=initial;e->configured=true;
    pmu_events_refresh(m);
    return true;
}

bool s5l8920_pmu_events_raise(s5l8920_t *m,uint32_t causes) {
    if (!m || !m->ram || !m->pmu_events.configured) return false;
    m->pmu_events.pending|=causes;
    pmu_events_refresh(m);
    return true;
}

bool s5l8920_pmu_status_input(s5l8920_t *m,uint32_t status) {
    if (!m || !m->ram) return false;
    m->pmu_events.status=status;m->pmu_events.status_valid=true;
    return true;
}

bool s5l8920_pmu_events_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];s5l8920_pmu_events_t *e=&m->pmu_events;
    if (!i->active || i->sequence!=sequence || i->address!=0x74u) return false;
    unsigned offset=0u,length=i->length;uint32_t value=0u,consume=0u;
    if (!i->write && e->configured && ((i->subaddress==1u && length==4u) ||
        (i->subaddress==2u && length==1u))) {
        offset=i->subaddress-1u;value=e->pending>>(offset*8u);
        consume=length==4u?UINT32_MAX:UINT32_C(0xff00);
    } else if (!i->write && e->status_valid && ((i->subaddress==5u && length==4u) ||
               (i->subaddress==7u && length==1u))) {
        value=e->status>>((i->subaddress-5u)*8u);
    } else if (i->subaddress>=9u && i->subaddress<=12u &&
               (length==1u || (i->subaddress==9u && length==4u))) {
        offset=i->subaddress-9u;
        uint8_t known=(uint8_t)(((1u<<length)-1u)<<offset);
        if (i->write) {
            for (unsigned n=0;n<length;n++) value|=(uint32_t)i->tx[n]<<(8u*n);
            if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
            uint32_t mask=length==4u?UINT32_MAX:(UINT32_C(0xff)<<(8u*offset));
            e->masks=(e->masks&~mask)|(value<<(8u*offset));e->masks_programmed|=known;
            pmu_events_refresh(m);
            return true;
        }
        if ((e->masks_programmed&known)!=known) return false;
        value=e->masks>>(8u*offset);
    } else return false;
    uint8_t bytes[4];
    for (unsigned n=0;n<sizeof bytes;n++) bytes[n]=(uint8_t)(value>>(8u*n));
    if (!s5l8920_i2c_complete(m,0u,sequence,true,bytes,length)) return false;
    if (consume) { e->pending&=~consume;pmu_events_refresh(m); }
    return true;
}

bool s5l8920_pmu_boot_state_configure(s5l8920_t *m,uint8_t initial) {
    if (!m || !m->ram) return false;
    if (m->pmu_boot_configured) return m->pmu_boot_initial==initial;
    if (m->pmu_boot_programmed) return false;
    m->pmu_boot_initial=m->pmu_boot_value=initial;m->pmu_boot_configured=true;
    return true;
}

bool s5l8920_pmu_boot_state_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    if (!i->active || i->sequence!=sequence || i->address!=0x74u ||
        i->subaddress!=S5L8920_PMU_BOOT_STATE_REGISTER || i->length!=1u) return false;
    if (i->write) {
        uint8_t value=i->tx[0];
        if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
        m->pmu_boot_value=value;m->pmu_boot_programmed=true;
        return true;
    }
    if (!m->pmu_boot_configured && !m->pmu_boot_programmed) return false;
    return s5l8920_i2c_complete(m,0u,sequence,true,&m->pmu_boot_value,1u);
}

bool s5l8920_pmu_saved_configure(s5l8920_t *m,unsigned reg,uint8_t initial) {
    if (!m || !m->ram || reg<S5L8920_PMU_SAVED_REGISTER ||
        reg>=S5L8920_PMU_SAVED_REGISTER+S5L8920_PMU_SAVED_COUNT) return false;
    unsigned index=reg-S5L8920_PMU_SAVED_REGISTER;uint8_t bit=(uint8_t)(1u<<index);
    s5l8920_pmu_saved_t *s=&m->pmu_saved;
    if (s->configured&bit) return s->initial[index]==initial;
    if (s->programmed&bit) return false;
    s->initial[index]=s->value[index]=initial;s->configured|=bit;
    return true;
}

bool s5l8920_pmu_saved_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    if (!i->active || i->sequence!=sequence || i->address!=0x74u || i->length!=1u ||
        i->subaddress<S5L8920_PMU_SAVED_REGISTER ||
        i->subaddress>=S5L8920_PMU_SAVED_REGISTER+S5L8920_PMU_SAVED_COUNT) return false;
    unsigned index=i->subaddress-S5L8920_PMU_SAVED_REGISTER;uint8_t bit=(uint8_t)(1u<<index);
    s5l8920_pmu_saved_t *s=&m->pmu_saved;
    if (!i->write) return ((s->configured|s->programmed)&bit)!=0u &&
        s5l8920_i2c_complete(m,0u,sequence,true,s->value+index,1u);
    uint8_t value=i->tx[0];
    if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
    s->value[index]=value;s->programmed|=bit;
    return true;
}

static unsigned pmu_voltage_index(unsigned reg) {
    if (reg==0x14u) return 0u;
    if (reg==0x23u) return 1u;
    if (reg>=0x2cu && reg<=0x2fu) return reg-0x2au;
    return S5L8920_PMU_VOLTAGE_REGISTERS;
}

bool s5l8920_pmu_voltage_configure(s5l8920_t *m,unsigned reg,uint8_t initial) {
    unsigned index=pmu_voltage_index(reg);
    if (!m || !m->ram || index==S5L8920_PMU_VOLTAGE_REGISTERS) return false;
    s5l8920_pmu_voltage_t *v=&m->pmu_voltage;uint8_t bit=(uint8_t)(1u<<index);
    if (v->configured&bit) return v->initial[index]==initial;
    if (v->programmed&bit) return false;
    v->initial[index]=v->value[index]=initial;v->configured|=bit;
    return true;
}

bool s5l8920_pmu_voltage_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    unsigned index=pmu_voltage_index(i->subaddress);
    if (!i->active || i->sequence!=sequence || i->address!=0x74u || i->length!=1u ||
        index==S5L8920_PMU_VOLTAGE_REGISTERS) return false;
    s5l8920_pmu_voltage_t *v=&m->pmu_voltage;uint8_t bit=(uint8_t)(1u<<index);
    bool known=((v->configured|v->programmed)&bit)!=0u;
    if (!i->write) return known && s5l8920_i2c_complete(m,0u,sequence,true,&v->value[index],1u);
    uint8_t value=i->tx[0],previous=v->value[index];
    if (i->subaddress==0x23u) {
        if (!known || ((value^previous)&0x3fu) || (previous&~value)) return false;
    } else if (!((i->subaddress==0x14u || i->subaddress==0x2fu) && !(value&0xe0u)) &&
               (!known || ((value^previous)&0xe0u))) return false;
    if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
    v->value[index]=value;v->programmed|=bit;
    return true;
}

static unsigned pmu_ldo_index(unsigned reg) {
    if (reg>=0x17u && reg<=0x22u) return reg-0x17u;
    if (reg==0x10u || reg==0x11u) return reg-4u;
    return S5L8920_PMU_LDO_REGISTERS;
}

bool s5l8920_pmu_ldo_configure(s5l8920_t *m,unsigned reg,uint8_t initial) {
    unsigned index=pmu_ldo_index(reg);
    if (!m || !m->ram || index==S5L8920_PMU_LDO_REGISTERS) return false;
    s5l8920_pmu_ldo_t *v=&m->pmu_ldo;uint16_t bit=(uint16_t)(1u<<index);
    if (v->configured&bit) return v->initial[index]==initial;
    if (v->programmed&bit) return false;
    v->initial[index]=v->value[index]=initial;v->configured|=bit;
    return true;
}

bool s5l8920_pmu_ldo_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    unsigned index=pmu_ldo_index(i->subaddress);
    if (!i->active || i->sequence!=sequence || i->address!=0x74u || i->length!=1u ||
        index==S5L8920_PMU_LDO_REGISTERS) return false;
    /* Eleven voltage fields, selector22, then enables10/11. These are logical
     * configuration masks, not assertions about electrical behavior. */
    static const uint8_t masks[S5L8920_PMU_LDO_REGISTERS]={
        0x1f,0x3f,0x1f,0x1f,0x1f,0x1f,0x1f,0x1f,0x0f,0x1f,0x1f,0x07,0xf8,0xf7};
    static const uint8_t boot[S5L8920_PMU_LDO_REGISTERS]={
        0x8a,0x06,0x8a,0xb8,0x6a,0xf0,0x4f,0xb6,0x44,0xba,0xd7,0x00,0xeb,0xbe};
    s5l8920_pmu_ldo_t *v=&m->pmu_ldo;uint16_t bit=(uint16_t)(1u<<index);
    bool known=((v->configured|v->programmed)&bit)!=0u;
    if (!i->write) return known && s5l8920_i2c_complete(m,0u,sequence,true,&v->value[index],1u);
    uint8_t value=i->tx[0];
    bool complete_image=index!=11u && value==boot[index];
    if (!complete_image && (!known || ((value^v->value[index])&~masks[index]))) return false;
    if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
    v->value[index]=value;v->programmed|=bit;
    return true;
}

bool s5l8920_pmu_config_service(s5l8920_t *m,uint64_t sequence) {
    if (!m || !m->ram) return false;
    const s5l8920_i2c_t *i=&m->i2c[0];
    s5l8920_pmu_config_t *c=&m->pmu_config;
    if (!i->active || i->sequence!=sequence || i->address!=0x74u) return false;
    if (i->subaddress==0x12u && i->length==2u) {
        /* Original D1755 start copies this complete suspend image from the
         * matching board's ldo-suspend-defaults. Other images and readback
         * have no established contract. Live regulator state is independent. */
        if (!i->write || i->tx[0]!=0u || i->tx[1]!=0x40u) return false;
        uint8_t value[2];memcpy(value,i->tx,sizeof value);
        if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
        memcpy(c->suspend,value,sizeof value);c->suspend_programmed=true;
        return true;
    }
    if (i->subaddress==S5L8920_PMU_CONFIG_CONTROL && i->length==1u) {
        if (!i->write) return c->control_programmed &&
            s5l8920_i2c_complete(m,0u,sequence,true,&c->control,1u);
        /* Only this complete configuration has verified stable readback. */
        if (i->tx[0]!=0x2au) return false;
        if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
        c->control=0x2au;c->control_programmed=true;
        return true;
    }
    if (i->subaddress>=0x50u && i->subaddress<=0x57u &&
        (i->length==1u || (i->subaddress==0x50u && i->length==8u))) {
        unsigned pin=i->subaddress-0x50u,length=i->length;
        uint8_t mask=(uint8_t)(((1u<<length)-1u)<<pin);
        if (!i->write) return (c->pins_programmed&mask)==mask &&
            s5l8920_i2c_complete(m,0u,sequence,true,c->pins+pin,length);
        uint8_t value[8];memcpy(value,i->tx,length);
        if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
        memcpy(c->pins+pin,value,length);c->pins_programmed|=mask;
        return true;
    }
    if (i->subaddress<0x59u || i->subaddress>0x5bu ||
        (i->length!=1u && !(i->subaddress==0x59u && i->length==3u))) return false;
    unsigned offset=i->subaddress-0x59u,length=i->length;
    uint8_t mask=(uint8_t)(((1u<<length)-1u)<<offset);
    if (!i->write) return (c->selectors_programmed&mask)==mask &&
        s5l8920_i2c_complete(m,0u,sequence,true,c->selectors+offset,length);
    uint8_t value[3];memcpy(value,i->tx,length);
    if (!s5l8920_i2c_complete(m,0u,sequence,true,NULL,0u)) return false;
    memcpy(c->selectors+offset,value,length);c->selectors_programmed|=mask;
    return true;
}

bool s5l8920_chipid_configure(s5l8920_t *m, unsigned offset, uint32_t value) {
    if (!m || !m->ram || offset>=16u || (offset&3u)) return false;
    unsigned index=offset/4u;
    if (m->chipid_configured&(1u<<index)) return m->chipid_words[index]==value;
    m->chipid_words[index]=value;
    m->chipid_configured|=(uint8_t)(1u<<index);
    return true;
}

bool s5l8920_clock_gate_configure(s5l8920_t *m, unsigned gate, uint32_t initial) {
    if (!m || !m->ram || gate>=S5L8920_CLOCK_GATE_COUNT) return false;
    s5l8920_clock_gate_t *g=&m->clock_gate[gate];
    if (g->configured) return g->initial==initial;
    g->initial=g->value=initial;
    g->configured=true;
    return true;
}

bool s5l8920_pll_configure(s5l8920_t *m, unsigned index, uint32_t initial,
                          uint32_t reference_hz, uint64_t settling_cycles) {
    if (!m || !m->ram || index>=S5L8920_PLL_COUNT || !settling_cycles ||
        (initial&~0x43f0ff0eu)) return false;
    s5l8920_pll_t *pll=&m->pll[index];
    if (pll->configured) return pll->initial==initial && pll->reference_hz==reference_hz &&
                               pll->settling_cycles==settling_cycles;
    pll->initial=pll->value=initial;
    pll->reference_hz=reference_hz;
    pll->settling_cycles=settling_cycles;
    pll->remaining=0u;
    pll->configured=true;
    return true;
}

bool s5l8920_pll_reference_clock(s5l8920_t *m, unsigned index, uint64_t cycles) {
    if (!m || !m->ram || index>=S5L8920_PLL_COUNT || !m->pll[index].configured) return false;
    s5l8920_pll_t *pll=&m->pll[index];
    if (cycles && !pll->reference_hz) return false;
    pll->remaining=cycles>=pll->remaining ? 0u : pll->remaining-cycles;
    return true;
}

bool s5l8920_pll_rate(const s5l8920_t *m, unsigned index,
                     uint64_t *numerator, uint32_t *denominator) {
    if (!m || !m->ram || index>=S5L8920_PLL_COUNT || !numerator || !denominator ||
        !m->pll[index].configured) return false;
    const s5l8920_pll_t *pll=&m->pll[index];
    if ((pll->value&1u) && (pll->remaining || !pll->reference_hz)) return false;
    uint64_t n=0u;uint32_t d=1u;
    if (pll->value&1u) {
        n=(uint64_t)pll->reference_hz*((pll->value>>8)&255u);
        d=((pll->value>>20)&63u)<<((pll->value>>1)&7u);
    }
    *numerator=n;*denominator=d;
    return true;
}

bool s5l8920_powerid_configure(s5l8920_t *m, uint32_t initial) {
    if (!m || !m->ram) return false;
    if (m->powerid.configured) return m->powerid.initial==initial;
    m->powerid.initial=m->powerid.value=initial;
    m->powerid.configured=true;
    return true;
}

bool s5l8920_miu_configure(s5l8920_t *m, uint32_t initial) {
    if (!m || !m->ram) return false;
    if (m->miu.configured) return m->miu.initial==initial;
    m->miu.initial=m->miu.value=initial;
    m->miu.configured=true;
    ram_boot_window(m,(initial&3u)==2u);
    return true;
}

bool s5l8920_usb_control_configure(s5l8920_t *m, uint32_t address, uint32_t initial) {
    if (!m || !m->ram) return false;
    int index=usb_control_index(address);
    if (index<0) return false;
    s5l8920_usb_control_t *control=&m->usb_control[index];
    if (control->configured) return control->initial==initial;
    control->initial=control->value=initial;
    control->configured=true;
    return true;
}

bool s5l8920_aes_key_disable_configure(s5l8920_t *m, uint32_t initial) {
    if (!m || !m->ram || initial>UINT16_MAX) return false;
    s5l8920_aes_key_disable_t *state=&m->aes_key_disable;
    if (state->configured) return state->initial==initial;
    state->initial=state->value=(uint16_t)initial;
    state->configured=true;
    return true;
}

bool s5l8920_cdma_attach(s5l8920_t *m,s5l8920_cdma_t *cdma) {
    if(!m || !m->ram || !cdma || !cdma->initialized ||
       cdma->servicing || endpoint_servicing(m) ||
       !m->clock_gate[S5L8920_CDMA_GATE].configured || access_failed(m))return false;
    if(m->cdma)return m->cdma==cdma;
    m->cdma=cdma;refresh_interrupts(m);return true;
}
bool s5l8920_cdma_board_service(s5l8920_t *m) {
    if(!m || !m->ram || !m->cdma || !m->clock_gate[S5L8920_CDMA_GATE].configured ||
       access_failed(m) || endpoint_servicing(m))return false;
    unsigned gate=m->clock_gate[S5L8920_CDMA_GATE].value&15u;
    if(!gate)return true;
    if(gate!=15u)return false;
    uint32_t remaining=m->cdma->channel[1].remaining;
    if(!s5l8920_cdma_service(m->cdma,cdma_ram,m))return false;
    if(remaining!=m->cdma->channel[1].remaining) {
        /* A DMA store can invalidate the local exclusive monitor. */
        m->cpu.excl_valid=false;m->cpu.a8_excl_size=0u;
    }
    refresh_interrupts(m);return true;
}

bool s5l8920_cdma_nand_board_service(s5l8920_t *m,unsigned channel,
                                    s5l8920_cdma_receive_fn receive,void *owner) {
    if(!m || !m->ram || !m->cdma || endpoint_servicing(m) || access_failed(m) ||
       !m->clock_gate[S5L8920_CDMA_GATE].configured || channel<S5L8920_CDMA_NAND_FIRST ||
       channel-S5L8920_CDMA_NAND_FIRST>=S5L8920_CDMA_NAND_COUNT)return false;
    unsigned gate=m->clock_gate[S5L8920_CDMA_GATE].value&15u;
    if(!gate)return true;
    if(gate!=15u)return false;
    unsigned index=channel-S5L8920_CDMA_NAND_FIRST;
    uint32_t remaining=m->cdma->nand[index].state.remaining;
    if(!s5l8920_cdma_nand_service(m->cdma,channel,cdma_ram,m,receive,owner))return false;
    if(remaining!=m->cdma->nand[index].state.remaining) {
        m->cpu.excl_valid=false;m->cpu.a8_excl_size=0u;
    }
    refresh_interrupts(m);return true;
}

bool s5l8920_iop_attach(s5l8920_t *m,s5l8920_iop_t *iop) {
    return s5l8920_iop_attach_guarded(m,iop,0,0);
}
bool s5l8920_iop_attach_guarded(s5l8920_t *m,s5l8920_iop_t *iop,
                                uint32_t base,uint32_t size) {
    if(size?(base<S5L8920_RAM_BASE || size>S5L8920_RAM_SIZE ||
             base-S5L8920_RAM_BASE>S5L8920_RAM_SIZE-size):base!=0)return false;
    if(!m || !m->ram || !iop || !iop->initialized || access_failed(m) ||
       !m->clock_gate[S5L8920_IOP_RESET_GATE].configured ||
       !m->clock_gate[S5L8920_IOP_DEPENDENCY_GATE].configured)return false;
    if(m->iop)return m->iop==iop && m->iop_reserved_base==base &&
                     m->iop_reserved_size==size;
    if(iop->reset_seen || iop->servicing ||
       (m->clock_gate[S5L8920_IOP_RESET_GATE].value&0x80000000u))return false;
    m->iop_reserved_base=base;m->iop_reserved_size=size;
    m->iop=iop;refresh_iop_fmi_interrupts(m);return true;
}

bool s5l8920_sdhc_attach(s5l8920_t *m,s5l8920_sdhc_t *sdhc) {
    if(!m || !m->ram || !sdhc || !sdhc->initialized || access_failed(m) ||
       endpoint_servicing(m) || (m->iop && m->iop->servicing) ||
       !m->clock_gate[S5L8920_SDHC_GATE].configured ||
       (m->clock_gate[S5L8920_SDHC_GATE].value&0x80000000u))return false;
    if(m->sdhc)return m->sdhc==sdhc;
    if(sdhc->reset_pending)return false;
    m->sdhc=sdhc;return true;
}
static bool sdhc_service_gate(s5l8920_t *m,uint32_t *gate) {
    if(!m || !m->ram || !m->sdhc || !m->sdhc->initialized || access_failed(m) ||
       endpoint_servicing(m) || (m->iop && m->iop->servicing) ||
       !m->clock_gate[S5L8920_SDHC_GATE].configured)return false;
    *gate=m->clock_gate[S5L8920_SDHC_GATE].value;
    return !(*gate&0x80000000u) && ((*gate&15u)==0u || (*gate&15u)==15u);
}
bool s5l8920_sdhc_board_service(s5l8920_t *m,bool clock_available) {
    uint32_t gate;if(!sdhc_service_gate(m,&gate))return false;
    return s5l8920_sdhc_service(m->sdhc,clock_available && (gate&15u)==15u);
}
bool s5l8920_sdhc_clock_board_service(s5l8920_t *m,bool source_available) {
    uint32_t gate;if(!sdhc_service_gate(m,&gate))return false;
    return !(gate&15u) || s5l8920_sdhc_clock_service(m->sdhc,source_available);
}

bool s5l8920_fmi_attach(s5l8920_t *m,unsigned bank,s5l8920_fmi_t *fmi) {
    if(!m || !m->ram || bank>=S5L8920_FMI_COUNT || !fmi || !fmi->initialized ||
       access_failed(m) || fmi->servicing || endpoint_servicing(m) ||
       !m->clock_gate[S5L8920_FMI_GATE+bank].configured)return false;
    if(m->fmi[bank])return m->fmi[bank]==fmi;
    for(unsigned n=0;n<S5L8920_FMI_COUNT;n++)if(m->fmi[n]==fmi)return false;
    if(fmi->enabled || fmi->pending || fmi->reset_asserted ||
       (m->clock_gate[S5L8920_FMI_GATE+bank].value&0x80000000u))return false;
    m->fmi[bank]=fmi;refresh_iop_fmi_interrupts(m);return true;
}
bool s5l8920_fmi_board_service_io(s5l8920_t *m,unsigned bank,
                                const s5l8920_fmi_endpoint_t *endpoint,
                                const s5l8920_fmi_status_device_t *status,void *owner) {
    if(!m || !m->ram || bank>=S5L8920_FMI_COUNT || !m->fmi[bank] ||
       !m->clock_gate[S5L8920_FMI_GATE+bank].configured || access_failed(m) || endpoint_servicing(m))return false;
    uint32_t gate=m->clock_gate[S5L8920_FMI_GATE+bank].value;
    if((gate&15u)!=0u && (gate&15u)!=15u)return false;
    if(!(gate&15u) || (gate&0x80000000u))return true;
    if(!s5l8920_fmi_service_io(m->fmi[bank],endpoint,status,owner))return false;
    refresh_iop_fmi_interrupts(m);return true;
}
bool s5l8920_fmi_board_service_endpoint(s5l8920_t *m,unsigned bank,
                                      const s5l8920_fmi_endpoint_t *endpoint,void *owner) {
    return s5l8920_fmi_board_service_io(m,bank,endpoint,NULL,owner);
}
bool s5l8920_fmi_board_service(s5l8920_t *m,unsigned bank,
                             s5l8920_fmi_device_fn device,void *owner) {
    const s5l8920_fmi_endpoint_t endpoint={device,NULL};
    return s5l8920_fmi_board_service_endpoint(m,bank,&endpoint,owner);
}
bool s5l8920_fmi_data_board_service(s5l8920_t *m,unsigned bank,
                                   s5l8920_fmi_data_fn receive,void *owner) {
    if(!m || !m->ram || bank>=S5L8920_FMI_COUNT || !m->fmi[bank] ||
       !m->clock_gate[S5L8920_FMI_GATE+bank].configured || access_failed(m) || endpoint_servicing(m))return false;
    uint32_t gate=m->clock_gate[S5L8920_FMI_GATE+bank].value;
    if((gate&15u)!=0u && (gate&15u)!=15u)return false;
    if(!(gate&15u) || (gate&0x80000000u))return true;
    if(!s5l8920_fmi_data_service(m->fmi[bank],receive,owner))return false;
    refresh_iop_fmi_interrupts(m);return true;
}
typedef struct { s5l8920_t *board;unsigned bank,lane; } fmi_dma_input_t;
static s5l8920_cdma_input_t fmi_dma_receive(void *owner,uint32_t peripheral,uint8_t *bytes,unsigned count) {
    fmi_dma_input_t *input=owner;s5l8920_t *m=input->board;
    if(peripheral!=S5L8920_FMI_BASE+input->bank*S5L8920_FMI_STRIDE+(input->lane?0x18u:0x14u))
        return S5L8920_CDMA_UNAVAILABLE;
    uint32_t gate=m->clock_gate[S5L8920_FMI_GATE+input->bank].value;
    if((gate&15u)!=0u && (gate&15u)!=15u)return S5L8920_CDMA_UNAVAILABLE;
    if(!(gate&15u) || (gate&0x80000000u))return S5L8920_CDMA_WAIT;
    s5l8920_fmi_data_result_t result=s5l8920_fmi_data_receive(m->fmi[input->bank],input->lane,bytes,count);
    return result==S5L8920_FMI_DATA_READY?S5L8920_CDMA_READY:
        result==S5L8920_FMI_DATA_WAIT?S5L8920_CDMA_WAIT:S5L8920_CDMA_UNAVAILABLE;
}
bool s5l8920_fmi_dma_board_service(s5l8920_t *m,unsigned channel) {
    if(!m || channel<S5L8920_CDMA_NAND_FIRST ||
       channel-S5L8920_CDMA_NAND_FIRST>=S5L8920_CDMA_NAND_COUNT)return false;
    unsigned bank=(channel-S5L8920_CDMA_NAND_FIRST)/2u,lane=(channel-S5L8920_CDMA_NAND_FIRST)%2u;
    if(!m->fmi[bank] || !m->clock_gate[S5L8920_FMI_GATE+bank].configured)return false;
    fmi_dma_input_t input={m,bank,lane};
    return s5l8920_cdma_nand_board_service(m,channel,fmi_dma_receive,&input);
}
static bool iop_signal_ap(void *owner,unsigned bank,uint32_t sources) {
    s5l8920_t *m=owner;
    if(bank>=S5L8920_VIC_COUNT || !vic_access_supported(&m->vic[bank],PL192_SOFTINT) ||
       !pl192_write(&m->vic[bank],PL192_SOFTINT,false,sources))return false;
    refresh_interrupts(m);return true;
}
static uint64_t iop_timebase(void *owner) {
    const s5l8920_t *m=owner;return m->timebase_ticks;
}
static bool iop_fmi(void *owner,unsigned bank,uint32_t offset,bool write,uint32_t *value) {
    s5l8920_t *m=owner;
    if(!m || !m->ram || !m->iop || !m->iop->servicing || !iop_enabled(m) ||
       access_failed(m) || endpoint_servicing(m) || bank>=S5L8920_FMI_COUNT ||
       (offset&3u) || !fmi_register_window(offset) || !fmi_enabled(m,bank) || !value)return false;
    /* Reuse the controller, not the AP bus: a refusal must leave the AP's
     * first-fault latch and CPU untouched. No endpoint work happens here. */
    return write?s5l8920_fmi_write(m->fmi[bank],offset,*value):
                 s5l8920_fmi_read(m->fmi[bank],offset,value);
}
static bool iop_sdhc(void *owner,uint32_t offset,unsigned size,bool write,uint32_t *value) {
    s5l8920_t *m=owner;
    if(!m || !m->ram || !m->iop || !m->iop->servicing || !iop_enabled(m) ||
       access_failed(m) || endpoint_servicing(m) || !sdhc_enabled(m) || !value ||
       (size!=1u && size!=2u && size!=4u) || (offset&(size-1u)) ||
       offset>S5L8920_SDHC_SIZE-size)return false;
    return write?s5l8920_sdhc_write(m->sdhc,offset,size,*value):
                 s5l8920_sdhc_read(m->sdhc,offset,size,value);
}
static bool iop_gate(void *owner,unsigned index,bool write,uint32_t *value) {
    s5l8920_t *m=owner;
    if(!m || !m->ram || !m->iop || !m->iop->servicing || !iop_enabled(m) ||
       access_failed(m) || endpoint_servicing(m) || index>=S5L8920_CLOCK_GATE_COUNT ||
       !value || !m->clock_gate[index].configured)return false;
    if(write)return clock_gate_write(m,index,*value);
    *value=m->clock_gate[index].value;return true;
}
arm_status_t s5l8920_iop_board_service(s5l8920_t *m) {
    if(!m || !m->ram || !m->iop || m->iop->servicing || access_failed(m) || endpoint_servicing(m) ||
       !m->clock_gate[S5L8920_IOP_RESET_GATE].configured ||
       !m->clock_gate[S5L8920_IOP_DEPENDENCY_GATE].configured)return ARM_HALT;
    unsigned a=m->clock_gate[S5L8920_IOP_RESET_GATE].value&15u;
    unsigned b=m->clock_gate[S5L8920_IOP_DEPENDENCY_GATE].value&15u;
    if((a && a!=15u) || (b && b!=15u))return ARM_HALT;
    if(!a || !b)return ARM_OK;
    if(!m->iop->initialized || !m->iop->reset_seen)return ARM_HALT;
    if(!m->iop->running || m->iop->reset_asserted)return ARM_OK;
    if(m->iop->failure.reason)return ARM_HALT;
    refresh_iop_fmi_interrupts(m);
    uint64_t before=m->iop->bytes_written;
    arm_status_t result=s5l8920_iop_service_with_gates(m->iop,iop_ram,iop_signal_ap,iop_timebase,
        iop_fmi,m->sdhc?iop_sdhc:NULL,iop_gate,m);
    if(before!=m->iop->bytes_written) {
        m->cpu.excl_valid=false;m->cpu.a8_excl_size=0u;
    }
    if(result==ARM_OK)refresh_iop_fmi_interrupts(m);
    return result;
}

bool s5l8920_dsim_attach(s5l8920_t *m,s5l8920_dsim_t *dsim) {
    if (!m || !m->ram || !dsim || !dsim->configured ||
        !m->clock_gate[S5L8920_DSIM_GATE].configured) return false;
    if (m->dsim) return m->dsim==dsim;
    m->dsim=dsim;return true;
}

static bool dsim_board_clock(s5l8920_t *m,uint64_t cycles,bool phy) {
    if (!m || !m->ram || !m->dsim || !m->dsim->configured ||
        !m->clock_gate[S5L8920_DSIM_GATE].configured) return false;
    unsigned enabled=m->clock_gate[S5L8920_DSIM_GATE].value&15u;
    if (!enabled) return true;
    if (enabled!=15u) return false;
    return phy?s5l8920_dsim_phy_clock(m->dsim,cycles):
        s5l8920_dsim_system_clock(m->dsim,cycles);
}

bool s5l8920_dsim_board_system_clock(s5l8920_t *m,uint64_t cycles) {
    return dsim_board_clock(m,cycles,false);
}

bool s5l8920_dsim_board_phy_clock(s5l8920_t *m,uint64_t cycles) {
    return dsim_board_clock(m,cycles,true);
}

bool s5l8920_dsim_board_escape_clock(s5l8920_t *m,uint64_t cycles) {
    if (!m || !m->ram || !m->dsim || !m->dsim->packet.configured ||
        !m->clock_gate[S5L8920_DSIM_GATE].configured) return false;
    unsigned gate=m->clock_gate[S5L8920_DSIM_GATE].value&15u;
    if (!gate) return true;
    return gate==15u && s5l8920_dsim_escape_clock(m->dsim,cycles);
}

bool s5l8920_pinot_attach(s5l8920_t *m,pinot_panel_t *panel) {
    if (!m || !m->ram || !panel || !panel->configured || !m->dsim || !m->dsim->packet.configured) return false;
    if (m->pinot) return m->pinot==panel;
    const s5l8920_gpio_pin_t *pin=&m->gpio[S5L8920_PINOT_RESET_PIN];
    if (!pin->programmed || (pin->control&0x7eu)!=0x12u) return false;
    for (unsigned i=0;i<S5L8920_SPI_COUNT;++i)
        if (m->spi_flash[i] && m->spi_flash_cs[i]==S5L8920_PINOT_RESET_PIN) return false;
    if (!pinot_panel_reset_pin(panel,(pin->control&1u)!=0u)) return false;
    m->pinot=panel;return true;
}
bool s5l8920_pinot_service(s5l8920_t *m) {
    if (!m || !m->ram || !m->pinot || !m->dsim || !m->clock_gate[S5L8920_DSIM_GATE].configured) return false;
    unsigned gate=m->clock_gate[S5L8920_DSIM_GATE].value&15u;
    if (!gate) return true;
    return gate==15u && pinot_panel_service(m->pinot,m->dsim);
}

bool s5l8920_swi_attach(s5l8920_t *m,s5l8920_swi_t *swi) {
    if (!m || !m->ram || !swi || !swi->configured || !m->clock_gate[S5L8920_SWI_GATE].configured) return false;
    if (m->swi) return m->swi==swi;
    m->swi=swi;return true;
}
bool s5l8920_swi_board_source_clock(s5l8920_t *m,uint64_t cycles) {
    if (!m || !m->ram || !m->swi || !m->swi->configured || !m->clock_gate[S5L8920_SWI_GATE].configured) return false;
    unsigned gate=m->clock_gate[S5L8920_SWI_GATE].value&15u;
    if (!gate) return true;
    return gate==15u && s5l8920_swi_source_clock(m->swi,cycles);
}

bool s5l8920_reset(s5l8920_t *m) {
    if (!m || !m->ram || endpoint_servicing(m)) return false;
    if (!arm_reset_profile(&m->cpu,&m->bus,ARM_ARCH_V7_CORTEX_A8)) return false;
    m->miu.value=m->miu.initial;
    m->ram_boot_window=m->miu.configured && (m->miu.value&3u)==2u;
    for (unsigned bank=0;bank<S5L8920_UART_COUNT;bank++) {
        s5l8920_uart_t *u=uart_bank(m,bank);
        s5l8920_uart_reset(u);u->no_modem=bank==0u;
        if (m->uart_divisor_configured[bank]) {
            u->ubrdiv=m->uart_divisor_initial[bank];u->programmed=16u;
        }
    }
    m->timebase_ticks=0u;
    m->dsim=NULL;
    m->pinot=NULL;
    m->swi=NULL;
    m->cdma=NULL;
    m->iop=NULL;
    m->iop_reserved_base=m->iop_reserved_size=0;
    m->sdhc=NULL;
    memset(m->fmi,0,sizeof m->fmi);
    memset(&m->deadline,0,sizeof m->deadline);
    for (unsigned gate=0;gate<S5L8920_CLOCK_GATE_COUNT;gate++)
        m->clock_gate[gate].value=m->clock_gate[gate].initial;
    memset(m->clock_selector,0,sizeof m->clock_selector);
    memset(&m->audio_nco,0,sizeof m->audio_nco);
    memset(&m->audio_routing,0,sizeof m->audio_routing);
    m->aes_key_disable.value=m->aes_key_disable.initial;
    memset(&m->dmc,0,sizeof m->dmc);
    m->dmc.state=S5L8920_DMC_CONFIG;
    for (unsigned bank=0;bank<S5L8920_DART_COUNT;bank++)
        s5l8920_dart_reset(&m->dart[bank]);
    for (unsigned bank=0;bank<S5L8920_SPI_COUNT;bank++)
        s5l8920_spi_reset(&m->spi[bank]);
    memset(m->spi_flash,0,sizeof m->spi_flash);
    memset(m->spi_flash_cs,0,sizeof m->spi_flash_cs);
    memset(m->spi_flash_gate,0,sizeof m->spi_flash_gate);
    memset(m->spi_flash_bias,0,sizeof m->spi_flash_bias);
    memset(m->spi_flash_bias_known,0,sizeof m->spi_flash_bias_known);
    m->powerid.value=m->powerid.initial;
    for (unsigned index=0;index<S5L8920_USB_CONTROL_COUNT;index++)
        m->usb_control[index].value=m->usb_control[index].initial;
    for (unsigned index=0;index<S5L8920_PLL_COUNT;index++) {
        m->pll[index].value=m->pll[index].initial;
        m->pll[index].remaining=0u;
    }
    for (unsigned bus=0;bus<S5L8920_I2C_COUNT;bus++) {
        uint64_t sequence=m->i2c[bus].sequence;
        memset(&m->i2c[bus],0,sizeof m->i2c[bus]);
        m->i2c[bus].sequence=sequence;
    }
    memset(m->gpio_pending,0,sizeof m->gpio_pending);
    m->gpio_irq=false;
    for (unsigned pin=0;pin<S5L8920_GPIO_PIN_COUNT;pin++) {
        m->gpio[pin].control=0u;
        m->gpio[pin].programmed=false;
        m->gpio[pin].inactive_valid=m->gpio[pin].inactive_high=false;
    }
    for (unsigned bank = 0; bank < S5L8920_VIC_COUNT; bank++) {
        pl192_reset(&m->vic[bank]);
        for (unsigned line = 0; line < 32u; line++)
            (void)pl192_set_line(&m->vic[bank],line,(m->input_levels[bank] & (1u << line)) != 0u);
    }
    s5l8920_clear_bus_failure(m);
    refresh_interrupts(m);
    return true;
}

bool s5l8920_init(s5l8920_t *m) {
    if (!m || m->ram) return false;
    uint8_t *ram = calloc(1u,S5L8920_RAM_SIZE);
    if (!ram) return false;
    memset(m,0,sizeof *m);
    m->ram = ram;
    m->bus = (arm_bus_t){.ctx=m,.read8=read8,.read16=read16,.read32=read32,
                        .write8=write8,.write16=write16,.write32=write32,
                        .host_ram=host_ram,.host_ram_write=host_ram,.access_failed=access_failed};
    if (s5l8920_reset(m)) return true;
    s5l8920_free(m);
    return false;
}

void s5l8920_free(s5l8920_t *m) {
    if (!m || endpoint_servicing(m)) return;
    free(m->ram);
    memset(m,0,sizeof *m);
}
