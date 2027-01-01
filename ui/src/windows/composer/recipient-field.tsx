import { X } from "lucide-react";
import { useContextMenu } from "../../components/context-menu";
import { copyEntry } from "../../components/text-menu";
import { type ReactNode, useId, useRef, useState } from "react";

const LOOKS_VALID = /^[^<>,;]*<[^\s<>@]+@[^\s<>@]+\.[^\s<>@]+>$|^[^\s<>@,;]+@[^\s<>@,;]+\.[^\s<>@,;]+$/;

/** Takes a list apart at its commas and semicolons, except those inside a quoted name. */
const split = (text: string) => (text.match(/(?:"[^"]*"|[^,;\n"])+/g) ?? []).map((part) => part.trim()).filter(Boolean);

interface RecipientFieldProps {
  label: string;
  value: string[];
  onChange: (value: string[]) => void;
  autoFocus?: boolean;
  children?: ReactNode;
}

export function RecipientField({ label, value, onChange, autoFocus, children }: RecipientFieldProps) {
  const openMenu = useContextMenu();
  const [text, setText] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const id = useId();
  const commit = (typed: string) => {
    const added = split(typed).filter((address) => !value.includes(address));
    if (added.length > 0) onChange([...value, ...added]);
    setText("");
  };
  const remove = (address: string) => onChange(value.filter((other) => other !== address));
  return (
    <div className="flex min-h-11 items-center gap-2 border-b border-line px-5">
      <label htmlFor={id} className="w-14 shrink-0 text-ink-2">
        {label}
      </label>
      <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5 py-1.5">
        {value.map((address) => {
          const isValid = LOOKS_VALID.test(address);
          // the name can claim anything, so the address stands beside it
          const start = address.lastIndexOf("<");
          const name = start > 0 ? address.slice(0, start).trim() : "";
          return (
            <span key={address} onContextMenu={(event) => openMenu(event, [copyEntry("Adresse kopieren", address), "line", { label: "Entfernen", icon: X, run: () => remove(address) }])} data-tip={isValid ? address : "Das ist keine gültige Adresse"} className={`flex h-7 max-w-full items-center gap-1 rounded-lg pr-1 pl-2.5 ${isValid ? "bg-field" : "bg-danger/12 text-danger"}`}>
              <button
                type="button"
                className="flex min-w-0 gap-1.5"
                aria-label={`${address} bearbeiten`}
                onClick={() => {
                  remove(address);
                  setText(address);
                  input.current?.focus();
                }}
              >
                {name && <span className="max-w-44 truncate">{name}</span>}
                <span className={`truncate ${name ? "text-ink-2" : ""}`}>{name ? address.slice(start + 1, -1) : address}</span>
              </button>
              <button type="button" data-tip="Entfernen" aria-label={`${address} entfernen`} onClick={() => remove(address)} className="grid size-5 place-items-center rounded-md hover:bg-selected">
                <X size={13} aria-hidden />
              </button>
            </span>
          );
        })}
        <input
          ref={input}
          id={id}
          autoFocus={autoFocus}
          value={text}
          spellCheck={false}
          onChange={(event) => (/[,;\n]$/.test(event.target.value) ? commit(event.target.value) : setText(event.target.value))}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              commit(text);
            } else if (event.key === "Backspace" && text === "") {
              onChange(value.slice(0, -1));
            }
          }}
          onPaste={(event) => {
            const pasted = event.clipboardData.getData("text");
            if (!/[,;\n]/.test(pasted)) return;
            event.preventDefault();
            commit(text + pasted);
          }}
          onBlur={() => commit(text)}
          className="h-7 min-w-40 flex-1 bg-transparent focus-visible:outline-none"
        />
      </div>
      {children}
    </div>
  );
}
