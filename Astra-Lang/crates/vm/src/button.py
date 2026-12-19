"""Optional modal Tk adapter. Only the exit status crosses the event boundary."""
import sys
import tkinter as tk
from tkinter import ttk

root = tk.Tk()
root.title(sys.argv[1])
root.minsize(320, 140)
clicked = False

def accept():
    global clicked
    clicked = True
    root.destroy()

button = ttk.Button(root, text=sys.argv[2], command=accept)
button.pack(expand=True, padx=32, pady=24)
root.bind("<Return>", lambda event: accept())
root.bind("<Escape>", lambda event: root.destroy())
root.mainloop()
sys.exit(10 if clicked else 0)
