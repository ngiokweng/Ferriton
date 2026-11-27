define i16 @f(i16 %x, i16 %y) {
entry:
 %v = srem i16 %x, %y
 ret i16 %v
}
