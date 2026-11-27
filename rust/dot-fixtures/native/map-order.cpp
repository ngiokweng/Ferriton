#include <unordered_map>
#include <iostream>
#include <cstdint>
#include <cstdlib>
int main(int argc, char** argv) {
  auto count=argc>1?std::strtoull(argv[1],nullptr,10):2049;
  uint64_t state=argc>2?std::strtoull(argv[2],nullptr,10):0x6a09e667f3bcc909ull;
  std::unordered_map<size_t,size_t> map;
  std::cout<<"{\"ids\":[";
  for(size_t i=0;i<count;++i) {
    state^=state<<13;state^=state>>7;state^=state<<17;
    size_t key=(i%13==0)?(i%64):state;
    if(i)std::cout<<',';std::cout<<key;
    map[key]=i;
  }
  std::cout<<"],\"order\":[";
  bool first=true;
  for(auto& entry:map){ if(!first)std::cout<<',';first=false;std::cout<<entry.first; }
  std::cout<<"],\"buckets\":"<<map.bucket_count()<<"}\n";
}
