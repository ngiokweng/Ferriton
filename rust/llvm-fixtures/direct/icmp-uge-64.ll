define i1 @f(i64 %x, i64 %y) {
entry:
 %v = icmp uge i64 %x, %y
 ret i1 %v
}
