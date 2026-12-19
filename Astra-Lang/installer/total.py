"""Mesmo cálculo de examples/total.astra, em Python."""
pagamentos = [150, None, 0]
total = sum(100 if x is None else x for x in pagamentos)
print(total)
