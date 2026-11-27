define i128 @f(i128 %x, i128 %y) {
entry:
 %v = sdiv i128 %x, %y
 ret i128 %v
}
