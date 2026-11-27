define i32 @f(i8 %x, i8 %y) {
entry:
 %v = sext i8 %x to i32
 ret i32 %v
}
