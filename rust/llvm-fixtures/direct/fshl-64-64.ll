declare i64 @llvm.fshl.i64(i64, i64, i64)
define i64 @f(i64 %x, i64 %y) {
entry:
 %v = call i64 @llvm.fshl.i64(i64 %x, i64 %y, i64 64)
 ret i64 %v
}
