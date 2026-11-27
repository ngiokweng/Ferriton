declare i16 @llvm.bswap.i16(i16)
define i16 @f(i16 %x, i16 %y) {
entry:
 %v = call i16 @llvm.bswap.i16(i16 %x)
 ret i16 %v
}
