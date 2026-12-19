#!/usr/bin/env python3
"""Build qed's word table from pinned releases of Open English WordNet and
VerbNet (step 37; scripts/fetch-lexicon.sh fetches and checks them).

    build-lexicon.py OEWN.xml.gz VERBNET_DIR OUT.tsv HEADER_LINE...

The table is read by crates/model/src/lexicon.rs for hints only: it never
decides whether a model is accepted. One record per line, tab-separated,
sorted, so the same releases give the same bytes:

    w  LEMMA  POS  SYNSET,...     senses of a word (POS n, v or a)
    f  LEMMA  FORM,...            irregular forms of a verb
    h  SYNSET  SYNSET,...         hypernyms of a noun or verb synset
    x  LEMMA  POS  LEMMA,...      antonyms
    c  CLASS  LEMMA,...           members of a VerbNet class (with its subclasses' own)
    r  CLASS  SYNTAX              a frame of a class, such as
                                  "NP:Agent V NP:Theme PREP:in|on NP:Location"

The input files are data, never run: XML is read with the standard parser,
which loads no external entity or DTD.
"""
import gzip
import os
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict

POS = {"n": "n", "v": "v", "a": "a", "s": "a"}


def synset(i):
    return i[5:] if i.startswith("oewn-") else i


def wordnet(path, rows):
    senses = defaultdict(set)
    forms = defaultdict(set)
    hyper = defaultdict(set)
    sense_word = {}
    antonym_ids = []
    with gzip.open(path, "rb") as f:
        lemma = pos = None
        for event, el in ET.iterparse(f, events=("start", "end")):
            tag = el.tag
            if event == "start":
                if tag == "LexicalEntry":
                    lemma = pos = None
                continue
            if tag == "Lemma":
                lemma = el.get("writtenForm").lower()
                pos = POS.get(el.get("partOfSpeech"))
            elif tag == "Form" and pos == "v":
                forms[lemma].add(el.get("writtenForm").lower())
            elif tag == "Sense" and pos:
                senses[(lemma, pos)].add(synset(el.get("synset")))
                sense_word[el.get("id")] = (lemma, pos)
                for rel in el.findall("SenseRelation"):
                    if rel.get("relType") == "antonym":
                        antonym_ids.append((lemma, pos, rel.get("target")))
            elif tag == "Synset":
                if POS.get(el.get("partOfSpeech")) in ("n", "v"):
                    for rel in el.findall("SynsetRelation"):
                        if rel.get("relType") in ("hypernym", "instance_hypernym"):
                            hyper[synset(el.get("id"))].add(synset(rel.get("target")))
                el.clear()
            elif tag == "LexicalEntry":
                el.clear()
    antonyms = defaultdict(set)
    for lemma, pos, target in antonym_ids:
        other = sense_word.get(target)
        if other and other[1] == pos:
            antonyms[(lemma, pos)].add(other[0])
    for (lemma, pos), ids in senses.items():
        rows.append(("w", lemma, pos, ",".join(sorted(ids))))
    for lemma, fs in forms.items():
        rows.append(("f", lemma, ",".join(sorted(fs))))
    for s, hs in hyper.items():
        rows.append(("h", s, ",".join(sorted(hs))))
    for (lemma, pos), xs in antonyms.items():
        rows.append(("x", lemma, pos, ",".join(sorted(xs))))


def syntax(frame):
    out = []
    for el in frame.find("SYNTAX"):
        if el.tag == "VERB":
            out.append("V")
        elif el.tag == "NP":
            out.append("NP:" + el.get("value"))
        elif el.tag == "PREP":
            value = (el.get("value") or "").split()
            out.append("PREP:" + "|".join(value) if value else "PREP")
        elif el.tag == "LEX":
            out.append("LEX:" + el.get("value").replace(" ", "_"))
        else:
            out.append(el.tag)
    return " ".join(out)


def vnclass(el, inherited, rows):
    cid = el.get("ID")
    members = {m.get("name").replace("_", " ").lower() for m in el.find("MEMBERS")}
    frames = list(inherited)
    for frame in el.find("FRAMES"):
        s = syntax(frame)
        if s not in frames:
            frames.append(s)
    if members:
        rows.append(("c", cid, ",".join(sorted(members))))
    for s in frames:
        rows.append(("r", cid, s))
    subs = el.find("SUBCLASSES")
    for sub in subs if subs is not None else []:
        vnclass(sub, frames, rows)


def verbnet(directory, rows):
    for name in sorted(os.listdir(directory)):
        if name.endswith(".xml"):
            vnclass(ET.parse(os.path.join(directory, name)).getroot(), [], rows)


def main():
    oewn, vn, out = sys.argv[1:4]
    rows = []
    wordnet(oewn, rows)
    verbnet(vn, rows)
    lines = sorted(set("\t".join(r) for r in rows))
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("# qed lexicon 1\n")
        for header in sys.argv[4:]:
            f.write("# " + header + "\n")
        for line in lines:
            f.write(line + "\n")


if __name__ == "__main__":
    main()
