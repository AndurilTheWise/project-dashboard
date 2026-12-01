interface SearchBoxProps {
  value: string;
  onChange: (value: string) => void;
}

/** Top-bar search. Escape clears it. */
export function SearchBox({ value, onChange }: SearchBoxProps) {
  return (
    <label className="search">
      <svg className="search__icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
        <circle cx="11" cy="11" r="7" />
        <path d="m20 20-3.5-3.5" />
      </svg>
      <input
        className="search__input"
        type="search"
        aria-label="Search Projects"
        placeholder="Search name, description, tag"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") onChange("");
        }}
      />
    </label>
  );
}
