declare i128 @llvm.fshl.i128(i128, i128, i128)
define i128 @f(i128 %x, i128 %y) {
entry:
 %v = call i128 @llvm.fshl.i128(i128 %x, i128 %y, i128 129)
 ret i128 %v
}
