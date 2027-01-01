import Image from "@tiptap/extension-image";
import Placeholder from "@tiptap/extension-placeholder";
import { EditorContent, useEditor, useEditorState } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { Bold, Italic, Link, List, ListOrdered, type LucideIcon, Quote, RemoveFormatting, Underline } from "lucide-react";
import { useState } from "react";
import { Button, IconButton, TextInput } from "./controls";

interface EditorProps {
  /** The first content. Later ones come from the user. */
  initialHtml: string;
  placeholder: string;
  autoFocus?: boolean;
  onChange: (html: string) => void;
  className?: string;
}

/** Takes out pictures that would be loaded from the internet: copied from a message, they would tell its sender. */
function withoutRemoteImages(html: string): string {
  if (!/<img/i.test(html)) return html;
  const { body } = new DOMParser().parseFromString(html, "text/html");
  for (const image of body.querySelectorAll('img:not([src^="data:image/"])')) image.remove();
  return body.innerHTML;
}

export function RichTextEditor({ initialHtml, placeholder, autoFocus = false, onChange, className = "" }: EditorProps) {
  const [link, setLink] = useState<string | null>(null);
  const editor = useEditor({
    extensions: [StarterKit.configure({ heading: false, codeBlock: false, link: { openOnClick: false, defaultProtocol: "https" } }), Image.configure({ allowBase64: true }), Placeholder.configure({ placeholder })],
    content: initialHtml,
    autofocus: autoFocus ? "start" : false,
    editorProps: { transformPastedHTML: withoutRemoteImages, attributes: { class: "rich-text min-h-full", "aria-label": placeholder } },
    onUpdate: ({ editor }) => onChange(editor.isEmpty ? "" : editor.getHTML()),
  });
  const active = useEditorState({
    editor,
    selector: ({ editor }) => ({
      bold: editor?.isActive("bold") ?? false,
      italic: editor?.isActive("italic") ?? false,
      underline: editor?.isActive("underline") ?? false,
      bulletList: editor?.isActive("bulletList") ?? false,
      orderedList: editor?.isActive("orderedList") ?? false,
      blockquote: editor?.isActive("blockquote") ?? false,
      link: editor?.isActive("link") ?? false,
    }),
  });
  if (!editor) return null;

  const tools: [LucideIcon, string, boolean, () => void, string?][] = [
    [Bold, "Fett", active?.bold ?? false, () => editor.chain().focus().toggleBold().run(), "Strg+B"],
    [Italic, "Kursiv", active?.italic ?? false, () => editor.chain().focus().toggleItalic().run(), "Strg+I"],
    [Underline, "Unterstrichen", active?.underline ?? false, () => editor.chain().focus().toggleUnderline().run(), "Strg+U"],
    [List, "Aufzählung", active?.bulletList ?? false, () => editor.chain().focus().toggleBulletList().run()],
    [ListOrdered, "Nummerierte Liste", active?.orderedList ?? false, () => editor.chain().focus().toggleOrderedList().run()],
    [Quote, "Zitat", active?.blockquote ?? false, () => editor.chain().focus().toggleBlockquote().run()],
    [Link, "Link", active?.link ?? false, () => setLink(link === null ? (editor.getAttributes("link").href ?? "") : null)],
    [RemoveFormatting, "Formatierung entfernen", false, () => editor.chain().focus().unsetAllMarks().clearNodes().run()],
  ];
  const applyLink = () => {
    const chain = editor.chain().focus().extendMarkRange("link");
    const url = link?.trim() ?? "";
    if (url === "") chain.unsetLink().run();
    else if (editor.state.selection.empty && !active?.link) chain.insertContent({ type: "text", text: url, marks: [{ type: "link", attrs: { href: url } }] }).run();
    else chain.setLink({ href: /^[a-z]+:/i.test(url) ? url : `https://${url}` }).run();
    setLink(null);
  };

  return (
    <div className={`flex min-h-0 flex-col ${className}`}>
      <div role="toolbar" aria-label="Formatierung" className="flex shrink-0 items-center gap-0.5 px-3 py-1.5">
        {tools.map(([icon, label, isActive, run, keys]) => (
          <IconButton key={label} icon={icon} label={label} keys={keys} active={isActive} onMouseDown={(event) => event.preventDefault()} onClick={run} />
        ))}
        {link !== null && (
          <form
            className="ml-2 flex flex-1 gap-1.5"
            onSubmit={(event) => {
              event.preventDefault();
              applyLink();
            }}
          >
            <TextInput autoFocus className="h-8" value={link} onChange={(event) => setLink(event.target.value)} onKeyDown={(event) => event.key === "Escape" && setLink(null)} placeholder="https://" aria-label="Linkziel" />
            <Button type="submit">{link.trim() === "" ? "Entfernen" : "Einfügen"}</Button>
          </form>
        )}
      </div>
      <EditorContent editor={editor} className="min-h-0 flex-1 overflow-y-auto px-5 py-2" />
    </div>
  );
}
