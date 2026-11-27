declare i64 @llvm.bswap.i64(i64)
define i64 @f(i64 %x, i64 %y) {
entry:
 %v = call i64 @llvm.bswap.i64(i64 %x)
 ret i64 %v
}
