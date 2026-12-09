ENTRY(_start)

PATH_SIZE   = 1024;
PARAMS_SIZE =  256;
STACK_SIZE  = 1024*64;

SECTIONS {
  . = 0;
  hdr : {
    LONG(0x554e454D);
    LONG(0x31305445);
    LONG(1);                                               // Header version
    LONG(_start);                                        // Program start
    LONG(END);                                             // Image size
    LONG(STACK_TOP); // Required amount of memory
    LONG(STACK_TOP); // Stack
    LONG(__kos_params);                            // Boot params
    LONG(FILE_END);                                        // Application path
  }

  .text : {
    *(.text)
    *(.text.*)
  }

  .data ALIGN(16) : {
    *(.rodata .rodata.*)
    *(const)
    *(CONST)
    *(.data .data.*)
    *(data)
  }

  /* Image covers code and data; .bss follows it */
  END = .;

  .bss ALIGN(16) : {*(.bss .bss.* COMMON)}

  FILE_END = .;
  __kos_params = FILE_END + PATH_SIZE;
  STACK_TOP = ALIGN(FILE_END + PATH_SIZE + PARAMS_SIZE + STACK_SIZE, 16);

  /DISCARD/ : { *(.eh_frame*) }
}
