declare i32 @llvm.bswap.i32(i32)
define i32 @f(i32 %x, i32 %y) {
entry:
 %v = call i32 @llvm.bswap.i32(i32 %x)
 ret i32 %v
}
