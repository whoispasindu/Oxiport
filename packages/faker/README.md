# oxiport-faker

A drop-in replacement for [Faker](https://github.com/joke2k/faker) with the filling in of names, addresses and lorem text
written in Rust. It has the same providers, methods, arguments and locales, and the same seed gives the same data.

The [website](https://oxiport.whoispasindu.workers.dev/tools/faker/) shows every benchmark and the main differences.

```sh
pip install oxiport-faker
```

```diff
-from faker import Faker
+from oxiport_faker import Faker
```

```python
fake = Faker("de_DE")
fake.seed_instance(4)
fake.name()
fake.address()
```

The command is `oxiport-faker`, and the pytest plugin gives the same `faker` fixture as the original.

## Speed

Lorem text, addresses, phone numbers and names are faster. Methods that only pick one item or a number, such as `first_name`,
`random_int` and `date`, run at the original's speed. Differences of a few percent between the runs below are chance.

| Operation | Faker | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| 200 × `text` | 12.2 ms | 1.58 ms | 7.7x |
| 1,000 × `word` | 5.43 ms | 0.651 ms | 8.3x |
| 1,000 × `sentence` | 8.32 ms | 1.56 ms | 5.3x |
| 1,000 × `numerify` | 2.36 ms | 0.87 ms | 2.7x |
| 500 × `bothify` | 1.86 ms | 0.849 ms | 2.1x |
| 500 × `phone_number` | 3.53 ms | 1.37 ms | 2.5x |
| 500 × `address` | 12.5 ms | 6.69 ms | 1.8x |
| 1,000 × `city` | 5.1 ms | 3.63 ms | 1.4x |
| 1,000 × `company` | 5.28 ms | 3.1 ms | 1.7x |
| 1,000 × `name` | 5.8 ms | 4.3 ms | 1.3x |
| 50 × `profile` | 6.81 ms | 4.57 ms | 1.4x |
| 500 × `email` | 4.31 ms | 2.98 ms | 1.4x |
| 200 × `credit_card_number` | 2.14 ms | 1.17 ms | 1.8x |
| 1,000 × `first_name` | 0.965 ms | 1 ms | 0.97x |
| 1,000 × `random_int` | 0.286 ms | 0.285 ms | 1x |
| 500 × `date` | 2.15 ms | 2.34 ms | 0.92x |
| 200 × `ipv4` | 4.23 ms | 4.29 ms | 1x |
| New German generator | 0.501 ms | 0.501 ms | 1x |
| Start Python and import the library | 444 ms | 440 ms | 1x |

## Compatibility

All 2,685 upstream tests of Faker 40.83.0 that can run on Windows pass here, unmodified. Values and the state of the random
number generator are also compared with the original for every provider method in every locale.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/faker/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the Python code and the data come from [Faker](https://github.com/joke2k/faker) by Daniele Faraglia and
contributors.

Released under the MIT license, the same as the original. The notices of the Rust crates inside the compiled files are in
`THIRD-PARTY-LICENSES.txt`.
