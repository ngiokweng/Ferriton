define i64 @f(i64 %x, i64 %y) {
entry:
 %v = urem i64 %x, %y
 ret i64 %v
}
