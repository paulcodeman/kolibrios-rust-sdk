import socket,struct
def csum(x):
    v=sum(struct.unpack("!%dH"%((len(x)+1)//2), x+b"\0"*(len(x)%2)))
    return (~((v&65535)+(v>>16)))&65535
def read(n):
    b=b""
    while len(b)<n:
        x=c.recv(n-len(b))
        if not x: raise EOFError
        b+=x
    return b
def send(x): c.sendall(struct.pack("!I",len(x))+x)
def uid(data,n): return struct.unpack_from("!H",data,n)[0]
ip=bytes((192,0,2,53))
guest=bytes((192,0,2,9))
mac=bytes.fromhex("0266aa000035")
question=b"\x08resolver\x04test\x00\x00\x01\x00\x01"
server=socket.socket()
server.bind(("127.0.0.1",0))
server.listen(1)
print(server.getsockname()[1],flush=True)
server.settimeout(35)
c,_=server.accept()
c.settimeout(30)
print("Local Ethernet link connected",flush=True)
try:
    while True:
        n=struct.unpack("!I",read(4))[0]
        if n>10000: break
        f=read(n)
        if len(f)<42: continue
        if f[12:14]==b"\x08\x06" and uid(f,20)==1 and f[38:42]==ip:
            a=struct.pack("!HHBBH",1,0x0800,6,4,2)+mac+ip+f[22:28]+f[28:32]
            send(f[6:12]+mac+b"\x08\x06"+a)
            print("ARP reply for fixture DNS address",flush=True)
            continue
        if f[12:14]!=b"\x08\x00" or f[23]!=17 or f[26:34]!=guest+ip: continue
        off=14+(f[14]&15)*4
        if uid(f,off+2)!=53: continue
        dns=f[off+8:off+uid(f,off+4)]
        if len(dns)<12: continue
        q=dns[12:]
        if q == b"\x06silent\x04test\x00\x00\x01\x00\x01":
            print("Intentionally no response for silent.test",flush=True)
            continue
        mapping={
            b"\x08servfail\x04test\x00\x00\x01\x00\x01":(2,[]),
            question:(0,[(198,51,100,77)]),
            b"\x05multi\x04test\x00\x00\x01\x00\x01":(0,[(198,51,100,91),(198,51,100,77),(198,51,100,91)]),
            b"\x07missing\x04test\x00\x00\x01\x00\x01":(3,[]),
            b"\x05empty\x04test\x00\x00\x01\x00\x01":(0,[]),
        }
        if q not in mapping: continue
        rcode,answers=mapping[q]
        ans=dns[:2]+struct.pack("!HHHHH",0x8180|rcode,1,len(answers),0,0)+q
        for ip_answer in answers:
            ans+=b"\xc0\x0c"+struct.pack("!HHIH",1,1,20,4)+bytes(ip_answer)
        u=struct.pack("!HHHH",53,uid(f,off),8+len(ans),0)+ans
        h=struct.pack("!BBHHHBBH",0x45,0,20+len(u),123,0,64,17,0)+ip+guest
        h=h[:10]+struct.pack("!H",csum(h))+h[12:]
        send(f[6:12]+mac+b"\x08\x00"+h+u)
        print("Answered",repr(q),"rcode",rcode,"records",answers,flush=True)
except (EOFError,TimeoutError): pass
