//! For tests: the copy that the program makes of a WBFS or CISO file before DolphinTool gets it. container_copy IMAGE OUT.gcz
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = sluggers::container::Container::open(a[1].as_ref()).unwrap().expect("a WBFS or CISO file");
    c.gcz(a[2].as_ref(), &|_| true).unwrap();
}
