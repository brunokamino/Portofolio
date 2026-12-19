from pathlib import Path
from astra_runtime import run_code, run_file

print(run_code('print("Olá da Astra!")').stdout, end="")
exemplo = Path(__file__).resolve().parent / "examples" / "total.astra"
print(run_file(exemplo).stdout, end="")
