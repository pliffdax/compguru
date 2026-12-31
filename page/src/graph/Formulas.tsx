import { useSpeech } from "../lib/language";
import { Symbol } from "../lib/Symbol";
import { Choice } from "./Choice";
import type { Formula, Functions, Term } from "./graph";
import { Inverse } from "./Inverse";
import { texts } from "./words";

/** Nobody reads a longer sum. A copy of it is whole. */
const most = 300;

/** `D2 = Q1 ¬x1 ∨ Q2` */
const plain = ({ name }: Formula, terms: Term[] | null) => {
  if (!terms) return `${name} = …`;
  const factor = ([name, value]: Term[number]) => (value ? name : `¬${name}`);
  const sum = terms.map((term) => term.map(factor).join(" ") || "1");
  return `${name} = ${sum.join(" ∨ ") || "0"}`;
};

/** Has to be called by the click itself: WebKit asks for that. */
export async function copyFunctions(
  functions: Functions | null,
  form: "least" | "full",
) {
  const all = [functions?.triggers ?? [], functions?.outputs ?? []];
  const parts = all.map((g) => g.map((f) => plain(f, f[form])).join("\n"));
  await navigator.clipboard.writeText(parts.filter(Boolean).join("\n\n"));
}

/** What the inputs of the flip-flops and the outputs are made of. */
export function Formulas({
  functions: { triggers, outputs, clash },
  form,
  onForm,
  clocked,
}: {
  functions: Functions;
  form: "least" | "full";
  onForm: (form: "least" | "full") => void;
  /** The outputs change at the clock only. */
  clocked: boolean;
}) {
  const { t } = useSpeech();
  const all = [...triggers, ...outputs];
  const rough = form === "least" && all.some((f) => !f.exact);
  const long = all.some((f) => !f[form]);
  if (!triggers.length && !outputs.length) return null;
  return (
    <div className="formulas">
      <Choice
        name={t(texts.form)}
        all={[
          ["least", t(texts.least)],
          ["full", t(texts.full)],
        ]}
        now={form}
        onChoose={onForm}
      />
      {rough && <p className="hint">{t(texts.rough)}</p>}
      {clash && form === "least" && <p className="hint">{t(texts.clash)}</p>}
      {long && <p className="hint">{t(texts.long)}</p>}
      <ul aria-label={t(texts.sets)}>
        {triggers.map((f) => (
          <Sum key={f.name} name={f.name} terms={f[form]} />
        ))}
      </ul>
      {outputs.length > 0 && (
        <ul aria-label={t(texts.out)}>
          {outputs.map((f) => (
            <Sum key={f.name} name={f.name} terms={f[form]} />
          ))}
        </ul>
      )}
      {clocked && outputs.length > 0 && (
        <p className="hint">{t(texts.clocked)}</p>
      )}
    </div>
  );
}

/** A long one goes on in the next line with a whole product. */
const Sum = ({ name, terms }: { name: string; terms: Term[] | null }) => (
  <li>
    <span>
      <Symbol name={name} /> ={" "}
    </span>
    <span>
      {terms?.length === 0 && "0"}
      {!terms && "…"}
      {terms?.slice(0, most).map((term, i) => (
        <span key={i}>
          {i > 0 && " "}
          <span className="term">
            {i > 0 && "∨ "}
            <Product term={term} />
          </span>
        </span>
      ))}
      {terms && terms.length > most && " ∨ …"}
    </span>
  </li>
);

const Product = ({ term }: { term: Term }) =>
  term.length === 0
    ? "1"
    : term.map(([name, value], i) => (
        <span key={i}>
          {i > 0 && "\u2009"}
          {value ? <Symbol name={name} /> : <Inverse name={name} />}
        </span>
      ));
