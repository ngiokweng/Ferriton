declare i128 @llvm.ctpop.i128(i128)
define i128 @f(i128 %x, i128 %y) {
entry:
 %v = call i128 @llvm.ctpop.i128(i128 %x)
 ret i128 %v
}
