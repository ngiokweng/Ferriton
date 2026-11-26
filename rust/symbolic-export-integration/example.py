def select(mem, index):
    return mem[index]

def store(mem, index, value):
    mem[index] = value
    return mem

def sx(bits, value):
    sign_bit = 1 << (bits - 1)
    return (value & (sign_bit - 1)) - (value & sign_bit)

def rol(value, rot, bits):
    return ((value << rot) | (value >> (bits - rot))) & ((0b1 << bits) - 1)

def ror(value, rot, bits):
    return ((value >> rot) | (value << (bits - rot))) & ((0b1 << bits) - 1)

def forall(variables, expr):
    return True

def bswap(value, size):
    v = value & 0xff
    for index in range(8, size, 8):
        v <<= 8
        v |= (value >> index) & 0xff
    return v

input_value = int(input())
ref_0 = input_value
ref_1 = ((ref_0 + 0x1) & 0xffffffffffffffff) # ADD(S) operation - 0x4000: add x0, x1, #1
ref_3 = (ref_1 ^ ref_0) # EOR operation - 0x4004: eor x0, x0, x1
