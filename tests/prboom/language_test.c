/* doom-core 1.3: the LANGUAGE parser of the Lume patch (u_zmapinfo.c), built on the PC
 * with stubs for the wad and the log. It includes the patched source, so the static
 * functions are reachable. Run by tests/prboom/run_language_test.sh in the builder.
 *
 * Cases: the section order (the language, its base, default, English), a section of
 * another language is dropped, entries with no section count as default, a later wad
 * wins over the Lume translation file and over an earlier wad, the Lume file is not
 * read in English, and the UTF-8 text becomes the wad font's Latin-1 capital or the
 * base letter. */
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "u_zmapinfo.c"

/* ---- stubs ------------------------------------------------------------- */

#define MAX_LUMPS 4
static const char *lump_text[MAX_LUMPS];
static int lump_count;
static const char *font_glyphs = "";  /* names of the STCFN lumps the "wad" has */

int W_ListNumFromName(const char *name, int lump)
{
  (void)name;
  return lump + 1 < lump_count ? lump + 1 : -1;
}

const void *W_CacheLumpNum(int lump) { return lump_text[lump]; }
int W_LumpLength(int lump) { return (int)strlen(lump_text[lump]); }
void W_UnlockLumpNum(int lump) { (void)lump; }

int (W_FindNumFromName)(const char *name, lumpinfo_namespace_t ns, int lump)
{
  (void)ns;
  (void)lump;
  return strstr(font_glyphs, name) ? 1 : -1;
}

int lprintf(OutputLevels pri, const char *fmt, ...)
{
  (void)pri;
  (void)fmt;
  return 0;
}

dbool deh_SetStringByMnemonic(const char *key, const char *value)
{
  (void)key;
  (void)value;
  return 0;
}

/* ---- helpers ----------------------------------------------------------- */

static int failures;

static void reset(const char *lang, const char *file)
{
  U_FreeLanguage();
  lump_count = 0;
  font_glyphs = "";
  if (lang)
    setenv("LANG", lang, 1);
  else
    unsetenv("LANG");
  setenv("LUME_PRBOOM_LANGUAGE", file, 1);
}

static void add_lump(const char *text) { lump_text[lump_count++] = text; }

static void expect(const char *name, const char *key, const char *want)
{
  const char *got = U_ZLanguageLookup(key);

  if ((!got && !want) || (got && want && !strcmp(got, want)))
  {
    printf("ok   %s\n", name);
    return;
  }
  printf("FAIL %s: %s = [%s], want [%s]\n", name, key, got ? got : "(none)", want ? want : "(none)");
  failures++;
}

static const char *write_file(const char *text)
{
  static char path[] = "/tmp/lume-language-XXXXXX";
  int fd;
  FILE *f;

  strcpy(path, "/tmp/lume-language-XXXXXX");
  fd = mkstemp(path);
  f = fdopen(fd, "w");
  fputs(text, f);
  fclose(f);
  return path;
}

int main(void)
{
  const char *none = "/nonexistent/language.txt";
  const char *lume = write_file(
      "[ptb]\nGOTARMOR = \"Pegou a armadura.\";\nQUITMSG = \"Sair do jogo?\";\n"
      "[es]\nGOTARMOR = \"Recogiste la armadura.\";\n");

  /* the section order, one source */
  reset("pt_BR.UTF-8", none);
  add_lump("[enu default]\nK = \"english\";\n[pt]\nK = \"portugues\";\n[ptb]\nK = \"brasil\";\n[fr]\nK = \"francais\";\n");
  expect("pt: the ptb section wins", "K", "brasil");

  reset("pt_BR.UTF-8", none);
  add_lump("[enu]\nK = \"english\";\n[default]\nK = \"default\";\n[pt]\nK = \"portugues\";\n");
  expect("pt: the base language next", "K", "portugues");

  reset("pt_BR.UTF-8", none);
  add_lump("[enu]\nK = \"english\";\n[default]\nK = \"default\";\n");
  expect("pt: default before English", "K", "default");

  reset("es_ES.UTF-8", none);
  add_lump("[enu default]\nK = \"english\";\n[esm]\nK = \"latino\";\n");
  expect("es: the esm base when es is missing", "K", "latino");

  reset("es_ES.UTF-8", none);
  add_lump("[enu]\nK = \"english\";\n[fr]\nK = \"francais\";\n");
  expect("es: another language is dropped, English stays", "K", "english");

  reset(NULL, none);
  add_lump("[enu default]\nK = \"english\";\n[ptb]\nK = \"brasil\";\n");
  expect("no LANG: English", "K", "english");

  reset("C", none);
  add_lump("K = \"no section\";\n");
  expect("English, a lump with no section: as before", "K", "no section");

  reset("pt_BR.UTF-8", none);
  add_lump("[enu]\nK = \"old\";\nK = \"new\";\n");
  expect("one section: the last definition wins", "K", "new");

  /* the sources */
  reset("pt_BR.UTF-8", lume);
  expect("pt: the Lume file", "GOTARMOR", "Pegou a armadura.");

  reset("es_ES.UTF-8", lume);
  expect("es: the Lume file", "GOTARMOR", "Recogiste la armadura.");
  expect("es: a key only in ptb is not taken", "QUITMSG", NULL);

  reset("en_US.UTF-8", lume);
  expect("English: the Lume file is not read", "GOTARMOR", NULL);

  reset("pt_BR.UTF-8", lume);
  add_lump("[ptb]\nGOTARMOR = \"Armadura do mod.\";\n");
  expect("pt: a wad's translation wins over the Lume file", "GOTARMOR", "Armadura do mod.");
  expect("pt: the other Lume keys stay", "QUITMSG", "Sair do jogo?");

  reset("pt_BR.UTF-8", lume);
  add_lump("[enu]\nGOTARMOR = \"Mod armor.\";\n");
  expect("pt: a wad's own English text wins over the Lume file", "GOTARMOR", "Mod armor.");

  reset("pt_BR.UTF-8", none);
  add_lump("[ptb]\nK = \"first\";\n");
  add_lump("[enu]\nK = \"second\";\n");
  expect("a later wad wins over an earlier one", "K", "second");

  /* the font */
  reset("pt_BR.UTF-8", none);
  add_lump("[ptb]\nK = \"Ação não é possível\";\n");
  /* ASCII keeps its case (the engine draws capitals); an accented letter is its
   * capital, here with no glyph: the base letter */
  expect("no accented glyph: the base letter", "K", "ACAo nAo E possIvel");

  reset("pt_BR.UTF-8", none);
  font_glyphs = "STCFN199 STCFN195";
  add_lump("[ptb]\nK = \"ação\";\n");
  expect("with the glyphs: the Latin-1 capital", "K", "a\xC7\xC3o");

  reset("es_ES.UTF-8", none);
  add_lump("[es]\nK = \"¿Qué? ¡Año!\";\n");
  expect("inverted marks dropped, n with tilde to N", "K", "QuE? ANo!");

  reset("pt_BR.UTF-8", none);
  add_lump("[ptb]\nK = \"“dito” — fim…\";\n");
  expect("typographic quotes, dash and ellipsis to ASCII", "K", "\"dito\" - fim...");

  reset("pt_BR.UTF-8", none);
  add_lump("[ptb]\nK = \"raw \xE9 byte\";\n");
  expect("a byte that is not UTF-8 stays", "K", "raw \xE9 byte");

  /* the repository's translation file, read by the engine's scanner (comments, sections) */
  if (getenv("REPO_LANGUAGE"))
  {
    reset("pt_BR.UTF-8", getenv("REPO_LANGUAGE"));
    expect("repo file, pt: a message, accents to base letters", "GOTHTHBONUS", "Pegou um bOnus de saUde.");
    expect("repo file, pt: a menu label", "LUME_M_YES", "SIM");
    reset("es_ES.UTF-8", getenv("REPO_LANGUAGE"));
    expect("repo file, es: the yes/no prompt", "PRESSYN", "A: sI   B: no");
    expect("repo file, es: a multi-line prompt keeps its newlines", "RESTARTLEVEL", "reiniciar el nivel?\n\n");
  }

  unlink(lume);
  if (failures)
  {
    printf("%d failure(s)\n", failures);
    return 1;
  }
  printf("all passed\n");
  return 0;
}
