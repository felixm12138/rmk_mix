MEMORY
{
  /* nRF52840 with MBR at 0x0000..0x0FFF:
     Compatible with BOTH Nordic Open DFU Bootloader (Holyiot-22046-USB, at 0xE0000)
     and Adafruit nRF52 UF2 Bootloader (nice!nano v2, at 0xF4000).
     RMK storage lives at 0xA0000..0xBFFFF, safely below both bootloaders. */
  FLASH : ORIGIN = 0x00001000, LENGTH = 1020K
  RAM : ORIGIN = 0x20000008, LENGTH = 255K
}
