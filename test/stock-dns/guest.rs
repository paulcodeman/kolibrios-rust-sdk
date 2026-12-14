use std::net::{SocketAddr, ToSocketAddrs};
unsafe extern "C"{fn __rust_kos_process_call(a:u32,b:u32,c:u32,d:u32,s:u32)->u32;}
fn main() {
    for (sub,value) in [(3,0x090200c0),(7,0x00ffffff),(5,0x350200c0)] {
        assert_ne!(unsafe{__rust_kos_process_call(76,0x10100|sub,value,0,0)},u32::MAX);
    }
    let v: Vec<_> = ("resolver.test",8080).to_socket_addrs().unwrap().collect();
    assert_eq!(v,["198.51.100.77:8080".parse::<SocketAddr>().unwrap()]);
    let b:Vec<_>=("255.255.255.255",65535).to_socket_addrs().unwrap().collect();
    assert_eq!(b,["255.255.255.255:65535".parse::<SocketAddr>().unwrap()]);
    assert_eq!(("bad\0name.test",80).to_socket_addrs().unwrap_err().kind(),std::io::ErrorKind::InvalidInput);
    let ipv6:Vec<_>=("::1",42).to_socket_addrs().unwrap().collect();
    assert_eq!(ipv6,["[::1]:42".parse::<SocketAddr>().unwrap()]);
    let mut many:Vec<_>=("multi.test",8000).to_socket_addrs().unwrap().collect();
    many.sort_unstable();
    assert_eq!(many,["198.51.100.77:8000".parse::<SocketAddr>().unwrap(),"198.51.100.91:8000".parse::<SocketAddr>().unwrap()]);
    println!("DNS MULTI PASS");
    assert_eq!(("missing.test",80).to_socket_addrs().unwrap_err().kind(),std::io::ErrorKind::NotFound);
    println!("DNS NXDOMAIN PASS");
    assert_eq!(("empty.test",80).to_socket_addrs().unwrap_err().kind(),std::io::ErrorKind::NotFound);
    let server_error = ("servfail.test",80).to_socket_addrs().unwrap_err();
    assert_eq!(server_error.kind(), std::io::ErrorKind::Other);
    assert_eq!(server_error.to_string(), "KolibriOS DNS lookup failed");
    let retryable = ("silent.test",80).to_socket_addrs().unwrap_err();
    assert_eq!(retryable.kind(), std::io::ErrorKind::Other);
    assert_eq!(retryable.to_string(), "KolibriOS DNS lookup temporarily failed");
    println!("DNS ERRORS PASS");
    let v2:Vec<_>=("resolver.test",8081).to_socket_addrs().unwrap().collect();
    assert_eq!(v2,["198.51.100.77:8081".parse::<SocketAddr>().unwrap()]);
    std::fs::write("/hd0/1/DNSDLL.OK", b"stock DNS: empty, servfail, unanswered, recovery pass").unwrap();
    println!("KOLIBRI STD DNS ANSWERS: PASS");
}
