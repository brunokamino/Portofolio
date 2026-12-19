import unittest
from astra_odbc import compile_plan


class Plans(unittest.TestCase):
    def setUp(self):
        self.plan = dict(schema="dbo", table="Pagos", fields=["Id", "Nome"],
                         filters=[["Nome", "=", "O'Brien"], ["Id", "!=", None]], limit=20)

    def test_bind(self):
        sql, values = compile_plan(self.plan)
        self.assertEqual(values, [20, "O'Brien"])
        self.assertEqual(sql, "SELECT TOP (?) [Id], [Nome] FROM [dbo].[Pagos] WHERE [Nome] = ? AND [Id] IS NOT NULL ORDER BY [Id]")

    def test_invalid(self):
        for change in [dict(table="a.b"), dict(limit=True), dict(fields=["a", "A"]),
                       dict(filters=[["Id", "LIKE", 1]]), dict(filters=[["Id", ">", None]])]:
            with self.assertRaises(ValueError):
                compile_plan({**self.plan, **change})


if __name__ == "__main__":
    unittest.main()
