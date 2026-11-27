define i32 @f(i8 %x, i8 %y) {
entry:
 %c = icmp eq i8 %x, %y
 %v = zext i1 %c to i32
 ret i32 %v
}
