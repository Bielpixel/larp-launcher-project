using System;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    private const string ReaderHeader = @"{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}{\f1 Consolas;}}{\colortbl;\red246\green239\blue246;\red198\green181\blue207;\red255\green176\blue154;\red155\green222\blue201;\red255\green217\blue137;}\viewkind4\uc1 ";
    private static void RtfText(StringBuilder b, string text)
    {
        foreach (char c in text) {
            if (c=='\\' || c=='{' || c=='}') b.Append('\\').Append(c);
            else if(c=='\t') b.Append(@"\tab ");
            else if(c<128) b.Append(c);
            else b.Append(@"\u").Append((short)c).Append('?');
        }
    }
    private static readonly Regex Level = new Regex(@"\b(TRACE|DEBUG|INFO|WARN(?:ING)?|ERROR|FATAL)\b",RegexOptions.Compiled);
    private static string LogDocument(string text)
    {
        var b=new StringBuilder(ReaderHeader);
        b.Append(@"\f1\fs22\sa60\cf1 ");
        string[] lines=text.Replace("\r\n","\n").Split('\n');
        for(int i=0;i<lines.Length;i++){
            if(i>0)b.Append(@"\par ");
            string line=lines[i]; Match hit=Level.Match(line);
            if(!hit.Success){RtfText(b,line);continue;}
            b.Append(@"{\cf2 "); RtfText(b,line.Substring(0,hit.Index)); b.Append('}');
            b.Append(hit.Value=="ERROR" || hit.Value=="FATAL" ? @"{\b\cf3 " : hit.Value.StartsWith("WARN") ? @"{\b\cf5 " : @"{\cf4 ");
            RtfText(b,hit.Value); b.Append('}'); RtfText(b,line.Substring(hit.Index+hit.Length));
        }
        return b.Append('}').ToString();
    }
    private static readonly Regex InlineMarkup=new Regex(@"\*\*(.+?)\*\*|\x60([^\x60]+)\x60|\[([^\]]+)\]\((https?://[^)\s]+)\)",RegexOptions.Compiled);
    private static void RenderReleaseNotes(RichTextBox view,string title,string subtitle,string markdown)
    {
        var b=new StringBuilder(ReaderHeader);
        b.Append(@"\f0\fs31\b\cf1 ");RtfText(b,title);b.Append(@"\par\b0\fs20\cf2 ");RtfText(b,subtitle);b.Append(@"\par ");
        bool code=false;
        foreach(string raw in markdown.Replace("\r\n","\n").Split('\n')){
            string line=raw.TrimEnd();
            if(line.TrimStart().StartsWith(new string((char)96,3)) || line.TrimStart().StartsWith("~~~")){code=!code;continue;}
            if(!code)line=Regex.Replace(line,@"^\s*>\s?","");
            if(line.Length==0){b.Append(@"{\fs8\par}");continue;}
            if(code){b.Append(@"{\f1\fs20\cf4 ");RtfText(b,line);b.Append(@"\par}");continue;}
            bool heading=Regex.IsMatch(line,@"^#{1,6}\s");
            line=Regex.Replace(line,@"^#{1,6}\s+","");
            line=Regex.Replace(line,@"^\s*[-*]\s+","•  ");
            line=Regex.Replace(line,@"^\[!(WARNING|NOTE|TIP|IMPORTANT|CAUTION)\]$","$1");
            b.Append(heading ? @"{\sb110\sa65\b\fs25\cf3 " : @"{\sa55\fs23\cf1 ");
            int pos=0;
            foreach(Match m in InlineMarkup.Matches(line)){
                RtfText(b,line.Substring(pos,m.Index-pos));
                if(m.Groups[1].Success){b.Append(@"{\b ");RtfText(b,m.Groups[1].Value);}
                else if(m.Groups[2].Success){b.Append(@"{\f1\fs21\cf4 ");RtfText(b,m.Groups[2].Value);}
                else{b.Append(@"{\cf4 ");RtfText(b,m.Groups[3].Value+" ("+m.Groups[4].Value+")");}
                b.Append('}');pos=m.Index+m.Length;
            }
            RtfText(b,line.Substring(pos));b.Append(@"\par}");
        }
        view.Rtf=b.Append('}').ToString();view.Select(0,0);view.ScrollToCaret();
    }
}
