"""List the direct DLL imports of the portable executable, without extra packages."""
from pathlib import Path
import json
import struct
import sys

path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "dist" / "Taskboard.exe"
data = path.read_bytes()
pe = struct.unpack_from("<I", data, 0x3C)[0]
count = struct.unpack_from("<H", data, pe + 6)[0]
optional = pe + 24
optional_size = struct.unpack_from("<H", data, pe + 20)[0]
magic = struct.unpack_from("<H", data, optional)[0]
directories = optional + (112 if magic == 0x20B else 96)
import_rva = struct.unpack_from("<I", data, directories + 8)[0]
sections = []
for i in range(count):
    address = optional + optional_size + i * 40
    virtual_size, virtual_address, raw_size, raw_pointer = struct.unpack_from("<IIII", data, address + 8)
    sections.append((virtual_address, max(virtual_size, raw_size), raw_pointer))

def offset(rva):
    for address, size, pointer in sections:
        if address <= rva < address + size:
            return pointer + rva - address
    return rva

imports = []
cursor = offset(import_rva)
while any(data[cursor:cursor + 20]):
    name = offset(struct.unpack_from("<I", data, cursor + 12)[0])
    imports.append(data[name:data.index(0, name)].decode("ascii"))
    cursor += 20
print(json.dumps(imports, indent=2))
