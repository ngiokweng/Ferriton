declare i8 @llvm.bswap.i8(i8)
define i8 @f(i8 %x, i8 %y) {
entry:
 %v = call i8 @llvm.bswap.i8(i8 %x)
 ret i8 %v
}
