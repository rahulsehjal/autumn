
# Starts a program on a desktop that nobody sees, waits for it, and ends it after a while.
import ctypes, sys, time
from ctypes import wintypes as w
class SI(ctypes.Structure):
    _fields_=[("cb",w.DWORD),("r",w.LPWSTR),("desk",w.LPWSTR),("title",w.LPWSTR)]+[(n,w.DWORD) for n in "x y xs ys xc yc fill flags".split()]+[("show",w.WORD),("cr",w.WORD),("r2",ctypes.c_void_p),("i",w.HANDLE),("o",w.HANDLE),("e",w.HANDLE)]
class PI(ctypes.Structure):
    _fields_=[("p",w.HANDLE),("t",w.HANDLE),("pid",w.DWORD),("tid",w.DWORD)]
u,k=ctypes.WinDLL("user32",use_last_error=True),ctypes.WinDLL("kernel32",use_last_error=True)
u.CreateDesktopW.restype=w.HANDLE
u.CreateDesktopW.argtypes=[w.LPCWSTR,w.LPCWSTR,ctypes.c_void_p,w.DWORD,w.DWORD,ctypes.c_void_p]
name=sys.argv[1]; limit=int(sys.argv[2]); args=sys.argv[3:]
desk=u.CreateDesktopW(name,None,None,0,0x10000000,None)
assert desk,ctypes.get_last_error()
si=SI(); si.cb=ctypes.sizeof(SI); si.desk="winsta0\\"+name
pi=PI(); line=ctypes.create_unicode_buffer(" ".join('"%s"'%a for a in args))
assert k.CreateProcessW(None,line,None,None,False,0x08000000,None,None,ctypes.byref(si),ctypes.byref(pi)),ctypes.get_last_error()
print("process",pi.pid,"on",name)
if k.WaitForSingleObject(pi.p,limit*1000)!=0:
    print("it took too long and was ended"); k.TerminateProcess(pi.p,1)
