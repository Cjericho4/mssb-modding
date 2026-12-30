// The few language parts that code without Rust's core library needs. Nothing about the game.
#[lang = "pointee_sized"] pub trait PointeeSized {}
#[lang = "meta_sized"] pub trait MetaSized: PointeeSized {}
#[lang = "sized"] pub trait Sized: MetaSized {}
#[lang = "copy"] pub trait Copy {}
#[lang = "freeze"] pub unsafe auto trait Freeze {}
#[lang = "legacy_receiver"] pub trait LegacyReceiver {}
impl<T: PointeeSized> LegacyReceiver for &T {}
#[lang = "sync"] pub unsafe trait Sync {}
unsafe impl<const N: usize> Sync for [u16; N] {}
unsafe impl<const N: usize> Sync for [[u32; 3]; N] {}
impl<T: PointeeSized> Copy for *mut T {}
impl<T: PointeeSized> Copy for *const T {}
macro_rules! op { ($l:literal $t:ident $f:ident $o:tt : $($p:ty)*) => {
    #[lang = $l] pub trait $t<R = Self> { type Output; fn $f(self, r: R) -> Self::Output; }
    $(impl $t for $p { type Output = $p; #[inline(always)] fn $f(self, r: $p) -> $p { self $o r } })* } }
op!("add" Add add + : u8 i8 u16 i16 u32 i32 usize isize f32);
op!("sub" Sub sub - : u8 i8 u16 i16 u32 i32 usize isize f32);
op!("mul" Mul mul * : u8 i8 u16 i16 u32 i32 usize isize f32);
op!("div" Div div / : f32);
op!("bitand" BitAnd bitand & : u8 i8 u16 i16 u32 i32 usize bool);
op!("bitor" BitOr bitor | : u8 i8 u16 i16 u32 i32 usize bool);
op!("bitxor" BitXor bitxor ^ : u8 i8 u16 i16 u32 i32 usize bool);
op!("shl" Shl shl << : u32 i32 usize);
op!("shr" Shr shr >> : u32 i32 usize);
#[lang = "not"] pub trait Not { type Output; fn not(self) -> Self::Output; }
#[lang = "neg"] pub trait Neg { type Output; fn neg(self) -> Self::Output; }
#[lang = "eq"] pub trait PartialEq<R: PointeeSized = Self>: PointeeSized { fn eq(&self, o: &R) -> bool; fn ne(&self, o: &R) -> bool; }
#[lang = "partial_ord"] pub trait PartialOrd<R: PointeeSized = Self>: PartialEq<R> + PointeeSized {
    fn lt(&self, o: &R) -> bool; fn le(&self, o: &R) -> bool; fn gt(&self, o: &R) -> bool; fn ge(&self, o: &R) -> bool; }
macro_rules! prim { ($($p:ty)*) => { $(
    impl Copy for $p {}
    impl PartialEq for $p { #[inline(always)] fn eq(&self, o: &$p) -> bool { *self == *o } #[inline(always)] fn ne(&self, o: &$p) -> bool { *self != *o } }
    impl PartialOrd for $p {
        #[inline(always)] fn lt(&self, o: &$p) -> bool { *self < *o } #[inline(always)] fn le(&self, o: &$p) -> bool { *self <= *o }
        #[inline(always)] fn gt(&self, o: &$p) -> bool { *self > *o } #[inline(always)] fn ge(&self, o: &$p) -> bool { *self >= *o } } )* } }
prim!(u8 i8 u16 i16 u32 i32 usize isize bool f32);
macro_rules! nots { ($($p:ty)*) => { $(impl Not for $p { type Output = $p; #[inline(always)] fn not(self) -> $p { !self } })* } }
nots!(u8 u16 u32 i32 usize bool);
impl Neg for i32 { type Output = i32; #[inline(always)] fn neg(self) -> i32 { -self } }
#[rustc_intrinsic] pub unsafe fn volatile_load<T>(src: *const T) -> T;
#[rustc_intrinsic] pub unsafe fn volatile_store<T>(dst: *mut T, val: T);
#[lang = "drop_glue"] fn drop_glue<T: PointeeSized>(_: &mut T) {}
