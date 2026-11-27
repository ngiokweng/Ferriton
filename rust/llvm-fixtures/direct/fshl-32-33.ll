declare i32 @llvm.fshl.i32(i32, i32, i32)
define i32 @f(i32 %x, i32 %y) {
entry:
 %v = call i32 @llvm.fshl.i32(i32 %x, i32 %y, i32 33)
 ret i32 %v
}
