declare i8 @llvm.fshl.i8(i8, i8, i8)
define i8 @f(i8 %x, i8 %y) {
entry:
 %v = call i8 @llvm.fshl.i8(i8 %x, i8 %y, i8 8)
 ret i8 %v
}
