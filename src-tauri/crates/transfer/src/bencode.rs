use std::collections::BTreeMap;

use crate::TransferError;

const MAX_DEPTH: usize = 64;
const MAX_NODES: usize = 4_000_000;

pub type Dict<'a> = BTreeMap<&'a [u8], Node<'a>>;

pub enum Value<'a> {
    Int(i128),
    Bytes(&'a [u8]),
    List(Vec<Node<'a>>),
    Dict(Dict<'a>),
}

pub struct Node<'a> {
    pub raw: &'a [u8],
    pub value: Value<'a>,
}

impl<'a> Node<'a> {
    pub fn as_int(&self) -> Option<i128> {
        match self.value {
            Value::Int(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&'a [u8]> {
        match self.value {
            Value::Bytes(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Node<'a>]> {
        match &self.value {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&Dict<'a>> {
        match &self.value {
            Value::Dict(entries) => Some(entries),
            _ => None,
        }
    }
}

pub fn decode(input: &[u8]) -> Result<Node<'_>, TransferError> {
    let mut reader = Reader {
        input,
        position: 0,
        nodes: 0,
    };
    let node = reader.node(0)?;
    if reader.position != input.len() {
        return Err(TransferError::InvalidBencode);
    }
    Ok(node)
}

struct Reader<'a> {
    input: &'a [u8],
    position: usize,
    nodes: usize,
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Result<u8, TransferError> {
        self.input
            .get(self.position)
            .copied()
            .ok_or(TransferError::InvalidBencode)
    }

    fn node(&mut self, depth: usize) -> Result<Node<'a>, TransferError> {
        self.nodes += 1;
        if depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err(TransferError::InvalidBencode);
        }
        let start = self.position;
        let value = match self.peek()? {
            b'i' => {
                self.position += 1;
                Value::Int(self.number_until(b'e')?)
            }
            b'0'..=b'9' => Value::Bytes(self.bytes()?),
            b'l' => {
                self.position += 1;
                let mut items = Vec::new();
                while self.peek()? != b'e' {
                    items.push(self.node(depth + 1)?);
                }
                self.position += 1;
                Value::List(items)
            }
            b'd' => {
                self.position += 1;
                let mut entries = Dict::new();
                while self.peek()? != b'e' {
                    let key = self.bytes()?;
                    let node = self.node(depth + 1)?;
                    if entries.insert(key, node).is_some() {
                        return Err(TransferError::InvalidBencode);
                    }
                }
                self.position += 1;
                Value::Dict(entries)
            }
            _ => return Err(TransferError::InvalidBencode),
        };
        Ok(Node {
            raw: &self.input[start..self.position],
            value,
        })
    }

    fn bytes(&mut self) -> Result<&'a [u8], TransferError> {
        if !self.peek()?.is_ascii_digit() {
            return Err(TransferError::InvalidBencode);
        }
        let length =
            usize::try_from(self.number_until(b':')?).map_err(|_| TransferError::InvalidBencode)?;
        let end = self
            .position
            .checked_add(length)
            .ok_or(TransferError::InvalidBencode)?;
        let value = self
            .input
            .get(self.position..end)
            .ok_or(TransferError::InvalidBencode)?;
        self.position = end;
        Ok(value)
    }

    fn number_until(&mut self, end: u8) -> Result<i128, TransferError> {
        let start = self.position;
        while self.peek()? != end {
            if self.position - start > 20 {
                return Err(TransferError::InvalidBencode);
            }
            self.position += 1;
        }
        let text = &self.input[start..self.position];
        self.position += 1;
        let digits = text.strip_prefix(b"-").unwrap_or(text);
        let canonical = match digits {
            [b'0'] => digits.len() == text.len(),
            [first, ..] => *first != b'0' && digits.iter().all(u8::is_ascii_digit),
            [] => false,
        };
        std::str::from_utf8(text)
            .ok()
            .filter(|_| canonical)
            .and_then(|text| text.parse().ok())
            .ok_or(TransferError::InvalidBencode)
    }
}

pub fn encode_int(value: i64) -> Vec<u8> {
    format!("i{value}e").into_bytes()
}

pub fn encode_bytes(value: &[u8]) -> Vec<u8> {
    let mut output = format!("{}:", value.len()).into_bytes();
    output.extend_from_slice(value);
    output
}

pub fn encode_list(items: impl IntoIterator<Item = Vec<u8>>) -> Vec<u8> {
    let mut output = vec![b'l'];
    items.into_iter().for_each(|item| output.extend(item));
    output.push(b'e');
    output
}

pub fn encode_dict(entries: &BTreeMap<&[u8], Vec<u8>>) -> Vec<u8> {
    let mut output = vec![b'd'];
    for (key, value) in entries {
        output.extend(encode_bytes(key));
        output.extend_from_slice(value);
    }
    output.push(b'e');
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_malformed_input() {
        let malformed: [&[u8]; 24] = [
            b"",
            b"i",
            b"ie",
            b"i-e",
            b"i-0e",
            b"i01e",
            b"i+1e",
            b"i1",
            b"i1 e",
            b"i999999999999999999999999e",
            b"5:abc",
            b"01:a",
            b"-1:a",
            b"99999999999999999999:a",
            b"l",
            b"li1e",
            b"d",
            b"d1:a",
            b"d1:ae",
            b"di1ei2ee",
            b"d1:ai1e1:ai2ee",
            b"i1ei2e",
            b"x",
            b"4:abc",
        ];
        for input in malformed {
            assert!(
                decode(input).is_err(),
                "{:?}",
                String::from_utf8_lossy(input)
            );
        }
    }

    #[test]
    fn every_truncation_and_single_byte_change_is_handled() {
        let input = b"d4:infod6:lengthi12e4:name3:abce4:listl1:ai-5eee";
        assert!(decode(input).is_ok());
        for end in 0..input.len() {
            assert!(decode(&input[..end]).is_err());
        }
        for index in 0..input.len() {
            for byte in 0..=255 {
                let mut changed = input.to_vec();
                changed[index] = byte;
                let _ = decode(&changed);
            }
        }
    }

    #[test]
    fn limits_depth() {
        let nested = |depth: usize| [vec![b'l'; depth], vec![b'e'; depth]].concat();
        assert!(decode(&nested(MAX_DEPTH)).is_ok());
        assert!(decode(&nested(MAX_DEPTH + 2)).is_err());
        assert!(decode(&nested(1_000_000)).is_err());
    }

    #[test]
    fn encoded_values_decode_and_keep_raw_bytes() {
        let list = encode_list([encode_int(-7), encode_bytes(b"\xff\x00")]);
        let dict = encode_dict(&BTreeMap::from([
            (b"b".as_slice(), list.clone()),
            (b"a", encode_int(0)),
        ]));
        assert_eq!(dict, b"d1:ai0e1:bli-7e2:\xff\x00ee");
        let node = decode(&dict).ok().unwrap();
        let entries = node.as_dict().unwrap();
        assert_eq!(entries[b"b".as_slice()].raw, list);
        assert_eq!(
            entries[b"b".as_slice()].as_list().unwrap()[0].as_int(),
            Some(-7)
        );
    }
}
