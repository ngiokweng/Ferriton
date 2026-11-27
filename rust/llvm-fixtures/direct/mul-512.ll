define i512 @f(i512 %x, i512 %y) {
entry:
 %v = mul i512 %x, %y
 ret i512 %v
}
