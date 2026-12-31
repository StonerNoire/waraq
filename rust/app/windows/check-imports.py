"""Stops the build if a program asks Windows for something Windows 7 doesn't have: it would not even start there."""
import re, subprocess, sys
OLD = {"advapi32", "bcrypt", "comdlg32", "dwmapi", "gdi32", "imm32", "kernel32", "msvcrt", "ntdll", "ole32", "shell32", "user32", "uxtheme"}
# Added after Windows 7, and the ones compilers and libraries are likeliest to reach for.
NEW = re.compile(r"WaitOnAddress|WakeByAddress|ProcessPrng|GetSystemTimePreciseAsFileTime|SetThreadDescription|GetThreadDescription|\w*ForDpi$|\w*DpiAwareness\w*|EnableNonClientDpiScaling|GetPointer\w*|\w*Pointer\w*Info\w*|CreateFile2|GetTempPath2|CopyFile2|\w*PseudoConsole|DiscardVirtualMemory|VirtualAlloc2|MapViewOfFile3|GetOverlappedResultEx|NtCreateNamedPipeFile|PathCch\w*|SetProcessMitigationPolicy|IsWow64Process2|RoInitialize")
bad = 0
for exe in sys.argv[1:]:
    dll, n = "", 0
    for l in subprocess.run(["x86_64-w64-mingw32-objdump", "-p", exe], capture_output=True, text=True, check=True).stdout.splitlines():
        if "DLL Name:" in l:
            dll = l.split()[-1].lower().removesuffix(".dll")
            if dll not in OLD: print(f"{exe}: needs {dll}.dll"); bad = 1
        elif m := re.match(r"^\s+[0-9a-f]+\s+(?:<none>\s+)?(?:[0-9a-f]+\s+)?([A-Za-z_]\w{3,})\s*$", l):
            n += 1
            if dll and NEW.fullmatch(m[1]): print(f"{exe}: {dll}!{m[1]} is newer than Windows 7"); bad = 1
    if n < 50: print(f"{exe}: could not read what it needs"); bad = 1
    else: print(f"{exe}: {n} system functions, all in Windows 7")
sys.exit(bad)
