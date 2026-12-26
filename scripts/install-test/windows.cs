// The installer's windows, read and pressed from outside, for in-sandbox.ps1. Compiled
// by Windows PowerShell 5.1, so C# 5.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace RgInstallTest
{
    public class Control
    {
        public IntPtr Handle;
        public int Id;
        public string Class;
        public string Text;
        public bool Visible;
        public bool Enabled;
        public bool Checked;
    }

    public class Window
    {
        public IntPtr Handle;
        public string Title;
        public bool Enabled;
        public Control[] Controls;
    }

    public static class Win
    {
        private delegate bool EnumProc(IntPtr h, IntPtr l);

        [DllImport("user32.dll")]
        private static extern bool EnumWindows(EnumProc f, IntPtr l);
        [DllImport("user32.dll")]
        private static extern bool EnumChildWindows(IntPtr p, EnumProc f, IntPtr l);
        [DllImport("user32.dll")]
        private static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
        [DllImport("user32.dll")]
        private static extern bool IsWindowVisible(IntPtr h);
        [DllImport("user32.dll")]
        private static extern bool IsWindowEnabled(IntPtr h);
        [DllImport("user32.dll")]
        private static extern int GetDlgCtrlID(IntPtr h);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        private static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
        [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageTimeoutW")]
        private static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, StringBuilder l, uint flags, uint ms, out IntPtr r);
        [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
        private static extern IntPtr SendInt(IntPtr h, uint m, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr r);
        [DllImport("user32.dll")]
        private static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);

        private const uint WM_GETTEXT = 0x000D, WM_COMMAND = 0x0111, BM_GETCHECK = 0x00F0, BM_SETCHECK = 0x00F1;
        private const uint ABORT_IF_HUNG = 2;

        private static string ClassOf(IntPtr h)
        {
            var s = new StringBuilder(256);
            GetClassNameW(h, s, s.Capacity);
            return s.ToString();
        }

        private static string TextOf(IntPtr h)
        {
            var s = new StringBuilder(2048);
            IntPtr r;
            SendText(h, WM_GETTEXT, (IntPtr)s.Capacity, s, ABORT_IF_HUNG, 1000, out r);
            return s.ToString();
        }

        /// <summary>The visible dialogs of these processes, with their controls.</summary>
        public static Window[] Of(int[] pids)
        {
            var found = new List<Window>();
            EnumProc top = delegate(IntPtr h, IntPtr l)
            {
                int pid;
                GetWindowThreadProcessId(h, out pid);
                if (Array.IndexOf(pids, pid) < 0 || !IsWindowVisible(h) || ClassOf(h) != "#32770") return true;
                var controls = new List<Control>();
                EnumProc child = delegate(IntPtr c, IntPtr l2)
                {
                    IntPtr on;
                    string cls = ClassOf(c);
                    on = IntPtr.Zero;
                    if (cls == "Button") SendInt(c, BM_GETCHECK, IntPtr.Zero, IntPtr.Zero, ABORT_IF_HUNG, 1000, out on);
                    controls.Add(new Control
                    {
                        Handle = c, Id = GetDlgCtrlID(c), Class = cls, Text = TextOf(c),
                        Visible = IsWindowVisible(c), Enabled = IsWindowEnabled(c), Checked = on == (IntPtr)1
                    });
                    return true;
                };
                EnumChildWindows(h, child, IntPtr.Zero);
                found.Add(new Window { Handle = h, Title = TextOf(h), Enabled = IsWindowEnabled(h), Controls = controls.ToArray() });
                return true;
            };
            EnumWindows(top, IntPtr.Zero);
            return found.ToArray();
        }

        public static void SetCheck(IntPtr radio, bool on)
        {
            IntPtr r;
            SendInt(radio, BM_SETCHECK, on ? (IntPtr)1 : IntPtr.Zero, IntPtr.Zero, ABORT_IF_HUNG, 2000, out r);
        }

        /// <summary>What a click on a dialog's button sends its dialog. Posted: a button can
        /// open a message box, and a sent message would wait for it.</summary>
        public static void Press(IntPtr dialog, int id, IntPtr button)
        {
            PostMessageW(dialog, WM_COMMAND, (IntPtr)id, button);
        }
    }
}
