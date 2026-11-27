declare i16 @llvm.fshl.i16(i16, i16, i16)
define i16 @f(i16 %x, i16 %y) {
entry:
 %v = call i16 @llvm.fshl.i16(i16 %x, i16 %y, i16 17)
 ret i16 %v
}
