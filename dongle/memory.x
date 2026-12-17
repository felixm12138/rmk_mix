MEMORY
{
  /* nRF52840 with MBR at 0x0000..0x0FFF:
     Matches Holyiot-22046-USB Nordic Open DFU Bootloader (bootloader at 0xE0000).
     Dongle bond storage lives at 0xA0000..0xA5FFF (6 sectors = 24 KiB). */
  FLASH : ORIGIN = 0x00001000, LENGTH = 1020K
  RAM : ORIGIN = 0x20000008, LENGTH = 255K
}
