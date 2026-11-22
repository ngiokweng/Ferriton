#include <cstdlib>
#include <iostream>
#include <string>
#include <vector>

#include <triton/aarch64Cpu.hpp>
#include <triton/arm32Cpu.hpp>
#include <triton/memoryAccess.hpp>
#include <triton/instruction.hpp>

namespace {

std::string hex_value(triton::uint512 value, triton::uint32 bytes) {
  static constexpr char digits[] = "0123456789abcdef";
  std::string result(bytes * 2, '0');
  for (triton::uint32 index = 0; index < bytes; index++) {
    auto byte = static_cast<triton::uint8>(value & triton::uint512(0xff));
    result[(bytes - index - 1) * 2] = digits[byte >> 4];
    result[(bytes - index - 1) * 2 + 1] = digits[byte & 0xf];
    value >>= 8;
  }
  return result;
}

std::string value(const triton::arch::arm::aarch64::AArch64Cpu& cpu, const char* name) {
  const auto& reg = cpu.getRegister(name);
  const auto raw = cpu.getConcreteRegisterValue(reg, false);
  if (reg.getBitSize() == 1) {
    return std::to_string(static_cast<triton::uint64>(raw));
  }
  const auto size = reg.getSize() ? reg.getSize() : 1;
  return hex_value(raw, size);
}

void require(bool condition, const char* message) {
  if (!condition) {
    std::cerr << "probe assertion failed: " << message << '\n';
    std::exit(1);
  }
}

} // namespace

int main(int argc, char** argv) {
  if (argc == 5 && std::string(argv[1]) == "--arm32-decode") {
    triton::arch::arm::arm32::Arm32Cpu cpu;
    cpu.setThumb(std::string(argv[2]) == "thumb");
    const auto address = std::stoull(argv[3], nullptr, 0);
    const std::string hex = argv[4];
    std::vector<triton::uint8> bytes;
    for (std::size_t i = 0; i < hex.size(); i += 2)
      bytes.push_back(static_cast<triton::uint8>(std::stoul(hex.substr(i, 2), nullptr, 16)));
    triton::arch::Instruction inst(address, bytes.data(), static_cast<triton::uint32>(bytes.size()));
    cpu.disassembly(inst);
    std::cout << std::boolalpha << "{\"operands\":[";
    bool first = true;
    for (const auto& op : inst.operands) {
      if (!first) std::cout << ',';
      first = false;
      switch (op.getType()) {
        case triton::arch::OP_REG:
          std::cout << "{\"reg\":{\"subtracted\":" << op.getConstRegister().isSubtracted() << "}}";
          break;
        case triton::arch::OP_IMM:
          std::cout << "{\"imm\":{\"subtracted\":" << op.getConstImmediate().isSubtracted() << "}}";
          break;
        case triton::arch::OP_MEM: {
          auto mem = op.getConstMemory();
          std::cout << "{\"mem\":{\"pc_relative\":\"0x" << std::hex << mem.getPcRelative()
                    << "\",\"index_subtracted\":" << mem.getIndexRegister().isSubtracted() << "}}";
          break;
        }
        default: return 2;
      }
    }
    std::cout << "]}\n";
    return 0;
  }
  using triton::arch::arm::aarch64::AArch64Cpu;
  AArch64Cpu cpu;
  cpu.setConcreteRegisterValue(cpu.getRegister("x0"), triton::uint512(0x1122334455667788ULL), false);
  const auto x0_initial = value(cpu, "x0");
  const auto w0_initial = value(cpu, "w0");
  cpu.setConcreteRegisterValue(cpu.getRegister("w0"), triton::uint512(0xaabbccdd), false);
  const auto x0_after_w0 = value(cpu, "x0");

  cpu.setConcreteRegisterValue(cpu.getRegister("xzr"), triton::uint512(0xffff), false);
  cpu.setConcreteRegisterValue(cpu.getRegister("wzr"), triton::uint512(0xffff), false);
  const auto xzr = value(cpu, "xzr");
  const auto wzr = value(cpu, "wzr");

  cpu.setConcreteRegisterValue(cpu.getRegister("spsr"), triton::uint512(0xffffffff), false);
  const auto flags_initial = value(cpu, "n") + value(cpu, "z") + value(cpu, "c") + value(cpu, "v");
  cpu.setConcreteRegisterValue(cpu.getRegister("c"), triton::uint512(0), false);
  const auto spsr_after_c_clear = value(cpu, "spsr");
  const auto c_after_clear = value(cpu, "c");

  triton::uint512 q0_value = (triton::uint512(0x1122334455667788ULL) << 64) | triton::uint512(0x99aabbccddeeff00ULL);
  cpu.setConcreteRegisterValue(cpu.getRegister("q0"), q0_value, false);
  const auto q0 = value(cpu, "q0");
  const auto v0 = value(cpu, "v0");
  const auto d0 = value(cpu, "d0");
  const auto s0 = value(cpu, "s0");
  cpu.setConcreteRegisterValue(cpu.getRegister("d0"), triton::uint512(0x0102030405060708ULL), false);
  const auto q0_after_d0 = value(cpu, "q0");

  const triton::uint64 tagged_address = 0x1000;
  cpu.setMemoryExclusiveTag(triton::arch::MemoryAccess(tagged_address, 4), true);
  const bool exclusive_full = cpu.isMemoryExclusive(triton::arch::MemoryAccess(tagged_address, 4));
  const bool exclusive_partial = cpu.isMemoryExclusive(triton::arch::MemoryAccess(tagged_address + 3, 2));
  const bool exclusive_outside = cpu.isMemoryExclusive(triton::arch::MemoryAccess(tagged_address + 4, 1));

  cpu.setConcreteMemoryValue(tagged_address, 0x5a, false);
  cpu.clear();
  const bool exclusive_after_clear = cpu.isMemoryExclusive(triton::arch::MemoryAccess(tagged_address, 4));
  const bool memory_after_clear = cpu.isConcreteMemoryValueDefined(tagged_address, 1);
  const auto x0_after_clear = value(cpu, "x0");

  AArch64Cpu clone(cpu);
  const bool clone_exclusive = clone.isMemoryExclusive(triton::arch::MemoryAccess(tagged_address, 4));
  clone.setMemoryExclusiveTag(triton::arch::MemoryAccess(tagged_address, 4), false);
  const bool clone_after_remove = clone.isMemoryExclusive(triton::arch::MemoryAccess(tagged_address, 4));
  const bool original_after_clone_remove = cpu.isMemoryExclusive(triton::arch::MemoryAccess(tagged_address, 4));

  using namespace triton::arch;
  using namespace triton::arch::arm::arm32;
  Arm32Cpu arm32;
  arm32.setConcreteRegisterValue(arm32.getRegister("r0"), triton::uint512(0x12345678), false);
  const auto r0 = hex_value(arm32.getConcreteRegisterValue(arm32.getRegister("r0"), false), 4);
  arm32.setMemoryExclusiveTag(MemoryAccess(0x2000, 4), true);
  const bool arm32_exclusive = arm32.isMemoryExclusive(MemoryAccess(0x2003, 2));
  arm32.clear();
  const bool arm32_exclusive_after_clear = arm32.isMemoryExclusive(MemoryAccess(0x2000, 4));

  require(x0_initial == "1122334455667788", "AArch64 x0 concrete register read/write");
  require(w0_initial == "55667788", "AArch64 w0 is x0 low 32 bits");
  require(x0_after_w0 == "11223344aabbccdd", "AArch64 w0 write preserves x0 high bits");
  require(xzr == "0000000000000000" && wzr == "00000000", "zero registers ignore writes");
  require(flags_initial == "1111" && c_after_clear == "0" && spsr_after_c_clear == "dfffffff", "AArch64 flags alias SPSR bits");
  require(q0 == "112233445566778899aabbccddeeff00" && v0 == q0, "AArch64 V0 aliases Q0");
  require(d0 == "99aabbccddeeff00" && s0 == "ddeeff00", "AArch64 vector scalar aliases");
  require(q0_after_d0 == "11223344556677880102030405060708", "AArch64 D0 write preserves upper Q0");
  require(exclusive_full && exclusive_partial && !exclusive_outside, "exclusive tags are byte-granular");
  require(exclusive_after_clear && !memory_after_clear && x0_after_clear == "0000000000000000", "clear retains exclusive tags but clears memory and registers");
  require(clone_exclusive && !clone_after_remove && original_after_clone_remove, "CPU clone copies independent exclusive tags");
  require(r0 == "12345678" && arm32_exclusive && arm32_exclusive_after_clear, "ARM32 register state and exclusive-tag behavior");

  std::cout << "{\"aarch64\":{"
            << "\"x0\":\"" << x0_initial << "\",\"w0\":\"" << w0_initial
            << "\",\"x0_after_w0\":\"" << x0_after_w0 << "\",\"xzr\":\"" << xzr
            << "\",\"wzr\":\"" << wzr << "\",\"flags_initial\":\"" << flags_initial
            << "\",\"spsr_after_c_clear\":\"" << spsr_after_c_clear << "\",\"c_after_clear\":\"" << c_after_clear
            << "\",\"q0\":\"" << q0 << "\",\"v0\":\"" << v0 << "\",\"d0\":\"" << d0
            << "\",\"s0\":\"" << s0 << "\",\"q0_after_d0\":\"" << q0_after_d0
            << "\",\"exclusive_full\":" << exclusive_full << ",\"exclusive_partial\":" << exclusive_partial
            << ",\"exclusive_outside\":" << exclusive_outside << ",\"exclusive_after_clear\":" << exclusive_after_clear
            << ",\"memory_after_clear\":" << memory_after_clear << ",\"x0_after_clear\":\"" << x0_after_clear
            << "\",\"clone_exclusive\":" << clone_exclusive << ",\"clone_after_remove\":" << clone_after_remove
            << ",\"original_after_clone_remove\":" << original_after_clone_remove << "},"
            << "\"arm32\":{\"r0\":\"" << r0 << "\",\"exclusive\":" << arm32_exclusive
            << ",\"exclusive_after_clear\":" << arm32_exclusive_after_clear << "}}\n";
}

