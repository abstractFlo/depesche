import { SHORTCUT_GROUPS } from "../shortcuts";

export function ShortcutsSection() {
  return (
    <div className="grid gap-7">
      {SHORTCUT_GROUPS.map(({ name, entries }) => (
        <section key={name}>
          <h3 className="mb-1 font-semibold">{name}</h3>
          <dl>
            {entries.map(([text, ...keys]) => (
              <div key={text} className="flex min-h-10 items-center gap-4 border-b border-line last:border-0">
                <dt className="min-w-0 flex-1 text-ink-2">{text}</dt>
                <dd className="flex shrink-0 gap-1.5">
                  {keys.map((key) => (
                    <kbd key={key} className="rounded-lg bg-field px-2 py-0.5 font-sans text-sm">
                      {key}
                    </kbd>
                  ))}
                </dd>
              </div>
            ))}
          </dl>
        </section>
      ))}
    </div>
  );
}
