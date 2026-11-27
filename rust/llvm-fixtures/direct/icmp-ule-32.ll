define i1 @f(i32 %x, i32 %y) {
entry:
 %v = icmp ule i32 %x, %y
 ret i1 %v
}
