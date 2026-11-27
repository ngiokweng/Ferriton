define i64 @f(i64 %x, i64 %y) {
entry:
 %v = srem i64 %x, %y
 ret i64 %v
}
