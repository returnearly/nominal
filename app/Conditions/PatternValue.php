<?php

declare(strict_types=1);

namespace App\Conditions;

final readonly class PatternValue
{
    /**
     * fnmatch() warns and returns false once the subject reaches this length.
     */
    private const int FNMATCH_MAX_SUBJECT_BYTES = 4096;

    public function __construct(public string $pattern) {}

    public function matches(mixed $value): bool
    {
        $subject = (string) $value;

        if (strlen($subject) < self::FNMATCH_MAX_SUBJECT_BYTES) {
            return fnmatch($this->pattern, $subject, FNM_CASEFOLD);
        }

        return $this->matchesUnbounded($this->pattern, $subject);
    }

    public function __toString(): string
    {
        return 'pat('.$this->pattern.')';
    }

    private function matchesUnbounded(string $pattern, string $subject): bool
    {
        $bytes = ! mb_check_encoding($pattern, 'UTF-8') || ! mb_check_encoding($subject, 'UTF-8');
        $tokens = $this->tokens($pattern, $bytes);

        if ($tokens === null) {
            return false;
        }

        $count = count($tokens);
        $length = strlen($subject);
        $tokenIndex = 0;
        $offset = 0;
        $star = null;
        $starOffset = 0;

        while ($offset < $length) {
            if ($tokenIndex < $count && $tokens[$tokenIndex][0] !== 'star') {
                $width = $this->width($subject, $offset, $bytes);
                $char = substr($subject, $offset, $width);

                if ($this->tokenMatches($tokens[$tokenIndex], $char)) {
                    $tokenIndex++;
                    $offset += $width;

                    continue;
                }
            }

            if ($tokenIndex < $count && $tokens[$tokenIndex][0] === 'star') {
                $star = $tokenIndex;
                $starOffset = $offset;
                $tokenIndex++;

                continue;
            }

            if ($star === null) {
                return false;
            }

            $tokenIndex = $star + 1;
            $starOffset += $this->width($subject, $starOffset, $bytes);
            $offset = $starOffset;
        }

        while ($tokenIndex < $count && $tokens[$tokenIndex][0] === 'star') {
            $tokenIndex++;
        }

        return $tokenIndex === $count;
    }

    /**
     * @return list<array{0: string, 1?: bool, 2?: array<string, true>, 3?: list<string>}>|null
     */
    private function tokens(string $pattern, bool $bytes): ?array
    {
        $tokens = [];
        $length = strlen($pattern);
        $offset = 0;

        while ($offset < $length) {
            $char = $pattern[$offset];

            if ($char === '\\') {
                if ($offset + 1 >= $length) {
                    return null;
                }

                $width = $this->width($pattern, $offset + 1, $bytes);
                $tokens[] = ['lit', $this->fold(substr($pattern, $offset + 1, $width))];
                $offset += 1 + $width;

                continue;
            }

            if ($char === '*') {
                if ($tokens === [] || end($tokens)[0] !== 'star') {
                    $tokens[] = ['star'];
                }
                $offset++;

                continue;
            }

            if ($char === '?') {
                $tokens[] = ['any'];
                $offset++;

                continue;
            }

            if ($char === '[') {
                $class = $this->classToken($pattern, $offset, $bytes);

                if ($class === null) {
                    $tokens[] = ['lit', $this->fold('[')];
                    $offset++;

                    continue;
                }

                [$token, $offset] = $class;
                $tokens[] = $token;

                continue;
            }

            $width = $this->width($pattern, $offset, $bytes);
            $tokens[] = ['lit', $this->fold(substr($pattern, $offset, $width))];
            $offset += $width;
        }

        return $tokens;
    }

    /**
     * @return array{0: array{0: string, 1: bool, 2: array<string, true>, 3: list<string>}, 1: int}|null
     */
    private function classToken(string $pattern, int $open, bool $bytes): ?array
    {
        $length = strlen($pattern);
        $offset = $open + 1;

        if ($offset >= $length) {
            return null;
        }

        $negated = false;

        if ($pattern[$offset] === '!' || $pattern[$offset] === '^') {
            $negated = true;
            $offset++;
        }

        $set = [];
        $posix = [];
        $first = true;
        $rangeStart = null;

        while ($offset < $length) {
            if ($pattern[$offset] === '\\' && $offset + 1 < $length) {
                $width = $this->width($pattern, $offset + 1, $bytes);
                $char = substr($pattern, $offset + 1, $width);
                $set[$this->fold($char)] = true;
                $rangeStart = $char;
                $first = false;
                $offset += 1 + $width;

                continue;
            }

            if ($pattern[$offset] === ']' && ! $first) {
                break;
            }

            if ($pattern[$offset] === '[' && ($offset + 1) < $length && $pattern[$offset + 1] === ':') {
                $end = strpos($pattern, ':]', $offset + 2);

                if ($end !== false) {
                    $posix[] = substr($pattern, $offset + 2, $end - ($offset + 2));
                    $rangeStart = null;
                    $first = false;
                    $offset = $end + 2;

                    continue;
                }
            }

            $endByte = ($offset + 1) < $length ? ord($pattern[$offset + 1]) : null;

            if (
                $pattern[$offset] === '-'
                && is_string($rangeStart)
                && strlen($rangeStart) === 1
                && $endByte !== null
                && $pattern[$offset + 1] !== ']'
                && $endByte < 0x80
            ) {
                $endChar = $pattern[$offset + 1];

                if (ord($rangeStart) <= $endByte) {
                    $this->addRange($set, $rangeStart, $endChar);
                } else {
                    unset($set[$this->fold($rangeStart)]);
                }

                $rangeStart = null;
                $first = false;
                $offset += 2;

                continue;
            }

            $width = $this->width($pattern, $offset, $bytes);
            $char = substr($pattern, $offset, $width);
            $set[$this->fold($char)] = true;
            $rangeStart = $char;
            $first = false;
            $offset += $width;
        }

        if ($offset >= $length || $pattern[$offset] !== ']') {
            return null;
        }

        return [['class', $negated, $set, $posix], $offset + 1];
    }

    /**
     * @param  array<string, true>  $set
     */
    private function addRange(array &$set, string $start, string $end): void
    {
        if (strlen($start) !== 1 || strlen($end) !== 1 || ord($start) > ord($end)) {
            return;
        }

        for ($byte = ord($start); $byte <= ord($end); $byte++) {
            $set[$this->fold(chr($byte))] = true;
        }
    }

    /**
     * @param  array{0: string, 1?: bool|string, 2?: array<string, true>, 3?: list<string>}  $token
     */
    private function tokenMatches(array $token, string $char): bool
    {
        if ($token[0] === 'any') {
            return true;
        }

        if ($token[0] === 'lit') {
            return $token[1] === $this->fold($char);
        }

        $folded = $this->fold($char);
        $matches = isset($token[2][$folded]);

        if (! $matches) {
            foreach ($token[3] ?? [] as $name) {
                if ($this->posix($name, $char)) {
                    $matches = true;
                    break;
                }
            }
        }

        return ($token[1] ?? false) ? ! $matches : $matches;
    }

    private function posix(string $name, string $char): bool
    {
        if (strlen($char) === 1) {
            return match ($name) {
                'alnum' => ctype_alnum($char),
                'alpha' => ctype_alpha($char),
                'blank' => $char === ' ' || $char === "\t",
                'cntrl' => ctype_cntrl($char),
                'digit' => ctype_digit($char),
                'graph' => ctype_graph($char),
                'lower' => ctype_lower($char),
                'print' => ctype_print($char),
                'punct' => ctype_punct($char),
                'space' => ctype_space($char),
                'upper' => ctype_upper($char),
                'xdigit' => ctype_xdigit($char),
                default => false,
            };
        }

        return match ($name) {
            'alnum' => preg_match('/^[\p{L}\p{Nd}]$/u', $char) === 1,
            'alpha', 'lower', 'upper' => $this->unicodeLetter($name, $char),
            'digit' => preg_match('/^\p{Nd}$/u', $char) === 1,
            'space' => preg_match('/^\s$/u', $char) === 1,
            default => false,
        };
    }

    private function unicodeLetter(string $name, string $char): bool
    {
        $property = match ($name) {
            'lower' => '\p{Ll}',
            'upper' => '\p{Lu}',
            default => '\p{L}',
        };

        return preg_match('/^'.$property.'$/u', $char) === 1;
    }

    private function fold(string $char): string
    {
        if (strlen($char) === 1) {
            return strtolower($char);
        }

        return mb_strtolower($char, 'UTF-8');
    }

    private function width(string $value, int $offset, bool $bytes): int
    {
        if ($bytes) {
            return 1;
        }

        $byte = ord($value[$offset]);
        $width = match (true) {
            $byte < 0x80 => 1,
            ($byte & 0xE0) === 0xC0 => 2,
            ($byte & 0xF0) === 0xE0 => 3,
            ($byte & 0xF8) === 0xF0 => 4,
            default => 1,
        };

        return min($width, strlen($value) - $offset);
    }
}
